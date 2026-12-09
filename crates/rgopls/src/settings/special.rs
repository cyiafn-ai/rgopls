//! The settings gopls reads in a way of their own.

use std::collections::BTreeMap;

use gosyntax::literal::quote;
use json::Value;
use lsptypes::gofmt::{self, Verb};

use super::fields::{Flag, Links, List, Switches};
use super::read::{self, go_type, members, wrong_type};
use super::{ENV, Kind, Settings};

/// The four annotations of the compiler's optimisation details.
const ANNOTATIONS: [&str; 4] = ["nil", "escape", "inline", "bounds"];

/// What gopls says when both code lenses for govulncheck are on.
const SUPERSEDED: &str = "The 'run_govulncheck' codelens is superseded by the 'vulncheck' codelens. Only 'vulncheck' should be set.";

/// The refusal of a setting gopls no longer has. `instead` names the
/// one to use, if there is one.
pub(super) fn deprecated(instead: &str) -> String {
    if instead.is_empty() {
        return "this setting is deprecated".to_owned();
    }
    format!("this setting is deprecated, use {} instead", quote(instead))
}

/// Reads `value` into `settings` as a setting of `kind`, which is one
/// of those this module is about. Every other kind is left alone.
pub(super) fn apply(settings: &mut Settings, kind: Kind, value: &Value<'_>) -> Result<(), String> {
    match kind {
        Kind::Env => env(settings, value),
        Kind::Filters => {
            let written = read::list(value)?;
            let filters: Result<_, _> = written.iter().map(|one| filter(one)).collect();
            settings.put_list(List::DIRECTORY_FILTERS, filters?);
            Ok(())
        }
        Kind::Templates => {
            let extensions = match value {
                Value::Null => Vec::new(),
                Value::Array(_) => read::list(value)?,
                Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Object(_) => {
                    let found = go_type(value);
                    return Err(format!(
                        "unexpected type {found} (want JSON array of string)"
                    ));
                }
            };
            settings.put_list(List::TEMPLATE_EXTENSIONS, extensions);
            Ok(())
        }
        Kind::Links => {
            settings.links = links(value)?;
            Ok(())
        }
        Kind::Annotations => {
            let annotations = annotations(value)?;
            settings.put_switches(Switches::ANNOTATIONS, annotations);
            Ok(())
        }
        Kind::Lenses { outdated } => lenses(settings, value, outdated),
        Kind::Staticcheck => {
            // gopls notes that the setting was given before it reads it.
            settings.put_flag(Flag::STATICCHECK_PROVIDED, true);
            settings.put_flag(Flag::STATICCHECK, read::flag(value)?);
            Ok(())
        }
        Kind::Flag(_)
        | Kind::Choice(_)
        | Kind::Span(_)
        | Kind::Size(_)
        | Kind::Text(_)
        | Kind::List(_)
        | Kind::Switches(_)
        | Kind::Complains(..)
        | Kind::Deprecated(_)
        | Kind::Ignored => Ok(()),
    }
}

/// Adds the strings of the object `value` to the environment. What
/// comes before a member that is no string is added all the same.
fn env(settings: &mut Settings, value: &Value<'_>) -> Result<(), String> {
    let Value::Object(object) = value else {
        return Err(wrong_type(value, "JSON object"));
    };
    // gopls makes the map before it reads the first member.
    settings.made |= ENV;
    for (name, value) in members(object) {
        let Value::String(text) = value else {
            let found = go_type(value);
            return Err(format!("invalid map value {found} (want string)"));
        };
        settings.env.insert(name.to_owned(), text.to_string());
    }
    Ok(())
}

/// The directory filter `written` as gopls keeps it, with no `/` at
/// the end. A filter starts with `+` or `-`, and `**` is the only
/// wildcard.
fn filter(written: &str) -> Result<String, String> {
    let Some(path) = written.strip_prefix(['+', '-']) else {
        return Err(format!("invalid filter {written}, must start with + or -"));
    };
    for segment in path.split('/').filter(|segment| *segment != "**") {
        let mut operators = ["?", "*"].into_iter();
        if let Some(operator) = operators.find(|one| segment.contains(one)) {
            return Err(format!(
                "invalid filter {written}, operator {operator} not supported. If you want to have this operator supported, consider filing an issue"
            ));
        }
    }
    Ok(written.trim_end_matches('/').to_owned())
}

/// What `linksInHover` set to `value` asks for.
fn links(value: &Value<'_>) -> Result<Links, String> {
    let asked = match value {
        Value::Bool(false) => Some(Links::Off),
        Value::Bool(true) => Some(Links::Target),
        Value::String(text) => (text == "gopls").then_some(Links::Gopls),
        Value::Null | Value::Number(_) | Value::Array(_) | Value::Object(_) => None,
    };
    asked.ok_or_else(|| {
        let shown = gofmt::format(Verb::Text, Some(value));
        format!("invalid value {shown}; expect false, true, or \"gopls\"")
    })
}

/// The annotations that the object `value` turns on and off, by their
/// names as gopls spells them. They take the place of what was set.
fn annotations(value: &Value<'_>) -> Result<BTreeMap<String, bool>, String> {
    let mut set = BTreeMap::new();
    for (name, on) in read::switches(value)? {
        match read::word(name, &ANNOTATIONS) {
            Ok(annotation) => set.insert(annotation.to_owned(), on),
            Err(refusal) => return Err(renamed(name).unwrap_or(refusal)),
        };
    }
    Ok(set)
}

/// The refusal of the annotation `name` when it is one of the four
/// names gopls once had for turning an annotation off.
fn renamed(name: &str) -> Option<String> {
    let now = match name {
        "noEscape" => "Escape",
        "noNilcheck" => "Nil",
        "noInline" => "Inline",
        "noBounds" => "Bounds",
        _ => return None,
    };
    Some(format!(
        "{} is deprecated, set \"{now}: false\" instead",
        quote(name)
    ))
}

/// Adds the bools of the object `value` to the code lenses. gopls takes
/// them and complains when the name of the setting is `outdated`, and
/// when the value turns on both lenses for govulncheck.
fn lenses(settings: &mut Settings, value: &Value<'_>, outdated: bool) -> Result<(), String> {
    let given = read::switches(value)?;
    let on = |lens: &str| given.contains(&(lens, true));
    let mut complaints = Vec::new();
    if outdated {
        complaints.push(deprecated("codelenses"));
    }
    if on("run_govulncheck") && on("vulncheck") {
        complaints.push(SUPERSEDED.to_owned());
    }
    let mut all = settings.switches(Switches::CODELENSES).clone();
    all.extend(given.into_iter().map(|(name, on)| (name.to_owned(), on)));
    settings.put_switches(Switches::CODELENSES, all);
    if complaints.is_empty() {
        return Ok(());
    }
    Err(complaints.join("\n"))
}
