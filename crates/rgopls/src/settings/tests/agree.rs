//! What `Settings::set` shows and stores, against what gopls's
//! `Options.Set` does.

use std::collections::BTreeMap;

use gosyntax::literal::quote;
use json::{Number as Json, Object, Value};

use super::super::table::{self, Kind};
use super::super::{Flag, Links, List, Settings, Switches};

/// gopls's answers for every setting with values of every kind, and
/// for some sequences. `tools/gofixtures/record.sh seeds` writes them.
const SEEDS: &[u8] = include_bytes!("seeds.tsv");

/// gopls's options before anything is set, a field and its JSON a
/// line. `tools/gofixtures/record.sh seeds` writes them.
const DEFAULTS: &str = include_str!("defaults.tsv");

/// The name of the Go field that the setting `name` is kept in.
fn field(name: &str) -> String {
    if name == "mcpTools" {
        return "MCPTools".to_owned();
    }
    let mut letters = name.chars();
    let first = letters.next().map(|first| first.to_ascii_uppercase());
    first.into_iter().chain(letters).collect()
}

/// A list of strings as JSON.
fn list(items: &[String]) -> Value<'static> {
    let strings = items.iter().map(|item| Value::String(item.clone().into()));
    Value::Array(strings.collect())
}

/// Switches as JSON, in the order of their names.
fn switches(settings: &Settings, of: Switches) -> Value<'static> {
    let mut object = Object::new();
    for (name, on) in settings.switches(of) {
        object.insert(name.clone(), Value::Bool(*on));
    }
    Value::Object(object)
}

/// What `settings` keeps for a setting of `kind`, as JSON.
fn kept(settings: &Settings, kind: Kind) -> Option<Value<'static>> {
    Some(match kind {
        Kind::Flag(flag) => Value::Bool(settings.flag(flag)),
        Kind::Choice(choice) => Value::String(settings.choice(choice).into()),
        Kind::Span(number) | Kind::Size(number) => {
            Value::Number(Json::Int(settings.number(number)))
        }
        Kind::Text(text) => Value::String(settings.text(text).to_owned().into()),
        Kind::List(of) => list(settings.list(of)),
        Kind::Switches(of) => switches(settings, of),
        Kind::Env => {
            let mut object = Object::new();
            for (name, value) in settings.env() {
                object.insert(name.clone(), Value::String(value.clone().into()));
            }
            Value::Object(object)
        }
        Kind::Filters => list(settings.list(List::DIRECTORY_FILTERS)),
        Kind::Templates => list(settings.list(List::TEMPLATE_EXTENSIONS)),
        Kind::Links => match settings.links() {
            Links::Off => Value::Bool(false),
            Links::Target => Value::Bool(true),
            Links::Gopls => Value::String("gopls".into()),
        },
        Kind::Annotations => switches(settings, Switches::ANNOTATIONS),
        Kind::Lenses { .. } => switches(settings, Switches::CODELENSES),
        Kind::Staticcheck => Value::Bool(settings.flag(Flag::STATICCHECK)),
        Kind::Complains(inner, _) => return kept(settings, *inner),
        Kind::Deprecated(_) | Kind::Ignored => return None,
    })
}

/// Every field of gopls's options that a setting writes, by its Go
/// name, with what `settings` keeps for it as JSON.
fn fields(settings: &Settings) -> BTreeMap<String, String> {
    let provided = Value::Bool(settings.flag(Flag::STATICCHECK_PROVIDED));
    let mut found =
        BTreeMap::from([("StaticcheckProvided".to_owned(), json::to_string(&provided))]);
    for (name, kind) in table::SETTINGS {
        let name = if matches!(kind, Kind::Lenses { .. }) {
            "Codelenses".to_owned()
        } else {
            field(name)
        };
        if let Some(value) = kept(settings, kind) {
            found.insert(name, json::to_string(&value));
        }
    }
    found
}

/// What `Settings::set` does with the values in the JSON array `input`,
/// each read into what the one before left, as the recorder writes it
/// for gopls: a line for each with the kind of message and the message,
/// or a dash, and then a line for each field that has changed.
fn answer(input: &[u8]) -> String {
    let Ok(Value::Array(steps)) = json::parse(input) else {
        return "the input is no array".to_owned();
    };
    let mut settings = Settings::default();
    let shown = |refused: Option<String>| {
        refused.map_or_else(
            || "-".to_owned(),
            |message| format!("1 {}", quote(&message)),
        )
    };
    let mut lines: Vec<String> = steps.iter().map(|step| shown(settings.set(step))).collect();
    let at_first = fields(&Settings::default());
    for (name, value) in fields(&settings) {
        if at_first.get(&name) != Some(&value) {
            lines.push(format!("{name}={value}"));
        }
    }
    lines.join("\n")
}

#[test]
fn settings_are_read_as_gopls_reads_them() {
    assert_eq!(recorded::compare_among(SEEDS, answer), Ok(1213));
}

#[test]
fn the_settings_start_as_those_of_gopls() {
    let recorded = DEFAULTS.lines().filter_map(|line| line.split_once('\t'));
    let recorded: BTreeMap<String, String> = recorded
        .map(|(name, value)| (name.to_owned(), value.to_owned()))
        .collect();
    assert_eq!(fields(&Settings::default()), recorded);
    assert_eq!(recorded.len(), 58);
}

/// Compares with the answers gopls gave for inputs built at random,
/// when `RGOPLS_SETTINGS` names the file `record.sh settings` wrote.
#[test]
fn settings_agree_with_gopls_on_recorded_inputs() {
    let Some(recorded) = recorded::file("RGOPLS_SETTINGS").unwrap() else {
        return;
    };
    let count = recorded::compare_among(&recorded, answer).unwrap();
    assert!(count > 100_000, "only {count} records");
}
