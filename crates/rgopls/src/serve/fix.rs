//! gopls's `ApplyFix` as the server runs it, for `codeAction/resolve`
//! and `workspace/executeCommand` alike: the arguments of
//! `gopls.apply_fix`, and the edits of the fixes that
//! `golang::codeaction::fixes` builds.

use std::io::Write;

use jsonrpc::ResponseError;
use lsptypes::{TypeId, Value};
use protocol::Range;

use super::checking;
use super::codeaction;
use super::location;
use super::lookup::{self, Read};
use super::overlay::Overlay;
use super::rename::written::Changes;
use super::server::Server;
use super::sync;
use crate::golang::File;
use crate::golang::codeaction::Typed;
use crate::golang::codeaction::fixes::{self, Fixed, Fixer};
use crate::kind::Kind;

/// gopls's `ApplyFixArgs`.
pub(super) struct FixArgs {
    /// The name of the fix.
    pub fix: String,
    /// The file.
    pub uri: String,
    /// The selection.
    pub range: Range,
    /// Whether the edits are answered, not sent to the editor.
    pub resolve: bool,
}

/// Why a fix gives no edits.
pub(super) enum Failed {
    /// gopls fails with this error.
    Worded(ResponseError<'static>),
    /// gopls fails in words that are not ported.
    Unworded(&'static str),
    /// What gopls does with the fix is not built: which fix, and on
    /// what if that is known.
    Unbuilt(String),
    /// What gopls does before it runs the fix is not built: the
    /// refusal.
    Refused(ResponseError<'static>),
}

/// The arguments of `gopls.apply_fix` in the JSON text `argument`, or
/// Go's error where they do not decode.
pub(super) fn args_of(argument: &[u8]) -> Result<FixArgs, String> {
    let tree = match TypeId::named("Args.ApplyFix").map(|kind| lsptypes::decode(kind, argument)) {
        Some(Ok(tree)) => tree,
        Some(Err(failure)) => return Err(failure.to_string()),
        // The table of types has the arguments of gopls.apply_fix.
        None => return Err(String::new()),
    };
    let value = tree.root();
    let field = |name: &str| value.field(name);
    let location = field("Location");
    let text = |value: Option<Value<'_, '_>>| value.map_or("", Value::text).to_owned();
    Ok(FixArgs {
        fix: text(field("Fix")),
        uri: text(location.and_then(|location| location.field("uri"))),
        range: sync::range(location.and_then(|location| location.field("range"))),
        resolve: field("ResolveEdits").is_some_and(Value::bool),
    })
}

/// Why a fix fails for a file that is no Go file: no package lists
/// one, but a file named as a Go file and opened in another language
/// can be in a package all the same.
fn not_go(uri: &str) -> Failed {
    if std::path::Path::new(uri)
        .extension()
        .is_some_and(|ext| ext == "go")
    {
        return Failed::Unworded("to Go files of another language");
    }
    let message = format!("no package metadata for file {uri}");
    Failed::Worded(ResponseError::new(0, message))
}

/// The edits of the fix `args` names, by file: gopls's `ApplyFix`.
///
/// # Errors
///
/// [`Failed`] where gopls fails or what it does is not built.
pub(super) fn edits<W: Write + Send>(
    server: &mut Server<W>,
    args: &FixArgs,
) -> Result<Changes, Failed> {
    let place = lookup::asked(server, &args.uri).map_err(Failed::Worded)?;
    let fixer = fixes::fixer(&args.fix);
    if fixer == Fixer::Unknown {
        let message = format!("no suggested fix function for {}", args.fix);
        return Err(Failed::Worded(ResponseError::new(0, message)));
    }
    if lookup::kind_of(server, place, &args.uri) != Some(Kind::Go) {
        return Err(not_go(&args.uri));
    }
    // gopls finds the package of the file before it runs any fixer, so
    // an unbuilt one is refused after the loads that takes.
    let held = match checking::held(server, place, &args.uri) {
        Ok(held) => held,
        Err(error) if error.message.starts_with("rgopls:") => return Err(Failed::Refused(error)),
        Err(error) => return Err(Failed::Worded(error)),
    };
    if fixer == Fixer::Unbuilt {
        return Err(Failed::Unbuilt(format!("with the fix {}", args.fix)));
    }
    let server = &*server;
    let (Some(view), Some(info)) = (server.views.get(place), held.info()) else {
        let unchecked = ResponseError::new(0, checking::UNCHECKED.to_owned());
        return Err(Failed::Refused(unchecked));
    };
    let typed = Typed {
        info,
        store: view.typed.store(),
        pkg: held.pkg(),
        package: held.package(),
        flawed: codeaction::flawed(server, &held),
    };
    let edits_of = |file: &File| {
        let span = file
            .positions(args.range)
            .map_err(|error| Failed::Worded(ResponseError::new(0, error.to_string())))?;
        let made = match fixes::fixed(&args.fix, file, typed, span) {
            Ok(Fixed::Edits(edits)) => edits,
            Ok(Fixed::Failed(error)) => return Err(Failed::Worded(ResponseError::new(0, error))),
            Err(unbuilt) => {
                let what = format!("with the fix {} on {}", args.fix, unbuilt.0);
                return Err(Failed::Unbuilt(what));
            }
        };
        let lines = server.session.overlay(&args.uri).map(Overlay::lines);
        let mapper = location::mapper(file.given(), lines);
        let ranges = made.into_iter().map(|edit| {
            let range = mapper.offset_range(edit.start.offset(), edit.end.offset());
            range.ok().map(|range| (range, edit.new))
        });
        ranges
            .collect::<Option<Vec<_>>>()
            .ok_or(Failed::Unworded("with edits outside the file"))
    };
    let edits = match lookup::parse_go(server, &args.uri, edits_of) {
        Read::Go(edits) => edits?,
        Read::Unread(error) => return Err(Failed::Worded(ResponseError::new(0, error))),
        Read::Other(_) => return Err(Failed::Unworded("to files that are not Go files")),
    };
    let file = (!edits.is_empty()).then(|| (args.uri.clone(), edits));
    Ok(file.into_iter().collect())
}
