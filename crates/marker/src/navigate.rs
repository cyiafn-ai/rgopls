//! The markers that ask where something is: `loc`, `defloc`, `def`,
//! `typedef`, `refs` and `implementation`.

use gosyntax::literal::quote;
use json::Value;
use protocol::{Location, Mapper, Range};

use crate::args::{self, Args};
use crate::locate;
use crate::named;
use crate::outcome::Halt;
use crate::run::{Bound, Mark, Run};
use crate::wire;

/// The parameters of a request about the start of `location`. `range` is
/// what the request says is selected, which is nothing for most.
pub fn place(location: &Location, range: Range) -> Value<'static> {
    Value::from([
        ("textDocument", wire::document(&location.uri)),
        ("position", wire::position(location.range.start)),
        ("range", wire::range(range)),
    ])
}

/// Checks that `location` is in a file the editor has open, as upstream's
/// editor does before some requests.
pub fn in_buffer(run: &Run<'_>, location: &Location) -> Result<(), String> {
    let name = locate::rel_path(run, &location.uri);
    let Some(content) = run.editor.buffer(&name) else {
        return Err(format!("buffer {} is not open", quote(&name)));
    };
    let offsets = Mapper::new(content).range_offsets(location.range);
    offsets.map(|_| ()).map_err(|error| error.to_string())
}

/// The locations a result holds: an array of them, or nothing.
pub fn locations(result: &Value<'_>) -> Vec<Location> {
    let items = result.as_array().unwrap_or_default();
    items.iter().filter_map(wire::location_of).collect()
}

/// Says how the places `got` differ from the places `want`, in any order.
pub fn differ(run: &mut Run<'_>, got: &[Location], want: &[Location]) -> Option<String> {
    let mut shown = |locations: &[Location]| {
        let mut shown: Vec<String> = locations.iter().map(|at| locate::show(run, at)).collect();
        shown.sort();
        shown
    };
    let want = shown(want);
    let got = shown(got);
    (got != want).then(|| {
        format!(
            "incorrect result locations: (got {}, want {}):\ngot: {got:#?}\nwant: {want:#?}",
            got.len(),
            want.len()
        )
    })
}

/// The places a server answered with, or the message of its error.
type Found = Result<Vec<Location>, String>;

/// What `textDocument/definition` gives for `source`.
fn definitions(run: &mut Run<'_>, source: &Location) -> Result<Found, Halt> {
    if let Err(error) = in_buffer(run, source) {
        return Ok(Err(error));
    }
    let params = place(source, Range::default());
    let answer = run.call("textDocument/definition", &params)?;
    Ok(answer.map(|result| locations(&result)))
}

/// `@loc(name, location)` binds a name to a place.
pub fn loc<'t>(run: &mut Run<'t>, mark: &Mark<'t>, args: &mut Args<'t>) -> Result<Bound, Halt> {
    let location = args.location(run, mark)?;
    args.end()?;
    Ok(Bound::Location(location))
}

/// `@defloc(name, location)` binds a name to the first definition of
/// what is at a place.
pub fn defloc<'t>(run: &mut Run<'t>, mark: &Mark<'t>, args: &mut Args<'t>) -> Result<Bound, Halt> {
    let source = args.location(run, mark)?;
    args.end()?;
    let found = definitions(run, &source)?.map_err(Halt::Fatal)?;
    let first = found.into_iter().next();
    first
        .map(Bound::Location)
        .ok_or_else(|| Halt::Fatal("no definitions".to_owned()))
}

/// What a marker asks about and the places it wants: its arguments.
struct Query {
    source: Location,
    want: Vec<Location>,
}

/// The arguments of a marker that asks about a place.
fn query(run: &Run<'_>, mark: &Mark<'_>, args: &mut Args<'_>) -> Result<Query, Halt> {
    let source = args.location(run, mark)?;
    let want = args.locations(run, mark)?;
    Ok(Query { source, want })
}

/// `@def(source, want...)` checks where the definitions are.
pub fn def<'t>(run: &mut Run<'t>, mark: &Mark<'t>, args: &mut Args<'t>) -> Result<(), Halt> {
    let Query { source, want } = query(run, mark, args)?;
    let got = definitions(run, &source)?
        .map_err(|error| Halt::Error(format!("definition request failed: {error}")))?;
    let difference = differ(run, &got, &want);
    difference.map_or(Ok(()), |difference| {
        Err(Halt::Error(format!("def failed: {difference}")))
    })
}

/// A request for places that a marker may want to fail.
struct Places {
    method: &'static str,
    /// Whether upstream asks through its editor, which first looks for
    /// the place in its buffers.
    through_editor: bool,
    /// What upstream calls the request, and how it starts the report of
    /// a difference.
    words: [&'static str; 2],
}

/// `@name(source, want..., err=matcher)` for a request that gives places:
/// checks them, or the error that the named argument `err` wants.
fn ask_places<'t>(
    run: &mut Run<'t>,
    mark: &Mark<'t>,
    args: &mut Args<'t>,
    places: &Places,
) -> Result<(), Halt> {
    let Query { source, want } = query(run, mark, args)?;
    let wanted_error = named::matcher(run, mark, "err");
    let open = if places.through_editor {
        in_buffer(run, &source)
    } else {
        Ok(())
    };
    let answer = match open {
        Ok(()) => run.call(places.method, &place(&source, source.range))?,
        Err(error) => Err(error),
    };
    let answer = answer.map(|result| locations(&result));
    let [request, differs] = places.words;
    if !wanted_error.is_empty() {
        args::check_error(run, mark, wanted_error, answer);
        return Ok(());
    }
    let got = match answer {
        Ok(got) => got,
        Err(error) => {
            let source = locate::show(run, &source);
            let message = format!("{request} at {source} failed: {error}");
            return Err(Halt::Error(message));
        }
    };
    let difference = differ(run, &got, &want);
    difference.map_or(Ok(()), |difference| {
        Err(Halt::Error(format!("{differs}: {difference}")))
    })
}

/// `@typedef(source, want..., err=matcher)` checks where the types of
/// what is at a place are defined.
pub fn typedef<'t>(run: &mut Run<'t>, mark: &Mark<'t>, args: &mut Args<'t>) -> Result<(), Halt> {
    let places = Places {
        method: "textDocument/typeDefinition",
        through_editor: true,
        words: ["typeDefinition", "typedef failed"],
    };
    ask_places(run, mark, args, &places)
}

/// `@implementation(source, want..., err=matcher)` checks what
/// implements, or is implemented by, what is at a place.
pub fn implementation<'t>(
    run: &mut Run<'t>,
    mark: &Mark<'t>,
    args: &mut Args<'t>,
) -> Result<(), Halt> {
    let places = Places {
        method: "textDocument/implementation",
        through_editor: false,
        words: ["implementation", "implementation"],
    };
    ask_places(run, mark, args, &places)
}

/// `@refs(source, want...)` checks the references to what is at a place.
/// The first of `want` is the declaration: the server is asked with and
/// without it.
pub fn refs<'t>(run: &mut Run<'t>, mark: &Mark<'t>, args: &mut Args<'t>) -> Result<(), Halt> {
    let Query { source, want } = query(run, mark, args)?;
    for declaration in [false, true] {
        let want = want.get(usize::from(!declaration).min(want.len())..);
        let mut params = place(&source, source.range);
        if let Some(params) = params.as_object_mut() {
            let context = Value::from([("includeDeclaration", declaration.into())]);
            params.insert("context", context);
        }
        let answer = run.call("textDocument/references", &params)?;
        let difference = match answer {
            Ok(result) => differ(run, &locations(&result), want.unwrap_or_default()),
            Err(error) => Some(error),
        };
        if let Some(difference) = difference {
            let message = format!("refs(includeDeclaration={declaration}) failed: {difference}");
            run.error(mark, &message);
        }
    }
    Ok(())
}
