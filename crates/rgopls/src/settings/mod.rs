//! The settings an editor sends: gopls's `settings.Options` as far as a
//! setting writes it, and `Options.Set`, which reads the settings out
//! of a JSON value and says in gopls's words which it refuses.
//!
//! An editor sends them as the `initializationOptions` of `initialize`
//! and as its answer to `workspace/configuration`.

use std::collections::BTreeMap;

use gosyntax::literal::quote;
use json::{Object, Value};

mod fields;
mod read;
mod special;
mod table;
#[cfg(test)]
mod tests;

pub use fields::{Choice, Flag, Links, List, Number, Switches, Text};
use table::Kind;

/// What a name that is not set says in [`Settings::switches`].
static NO_SWITCHES: BTreeMap<String, bool> = BTreeMap::new();

/// The bit of [`Settings::made`] for the environment. The sets of
/// switches have the bits below it, each by its place.
const ENV: u8 = 1 << 7;

/// What the settings say, with gopls's defaults for those not sent.
///
/// Two are equal when gopls's `reflect.DeepEqual` says so of its
/// options, which is how it finds that the settings of a folder
/// changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    /// The bits of the flags that are on.
    flags: u32,
    /// The word of each choice, by its place.
    choices: [&'static str; 11],
    /// Each number, by its place.
    numbers: [i64; 5],
    /// Each text, by its place.
    texts: [String; 2],
    /// Each list, by its place.
    lists: [Vec<String>; 5],
    /// Each set of switches, by its place.
    switches: [BTreeMap<String, bool>; 7],
    /// What `env` adds to the environment of the `go` command.
    env: BTreeMap<String, String>,
    /// What `linksInHover` asks for.
    links: Links,
    /// The maps that are there: a bit for each set of switches and
    /// one for the environment. Go tells a map that was made from one
    /// that never was, also when nothing is in either. A setting makes
    /// its map, and what a folder inherits has the maps with something
    /// in them.
    made: u8,
}

impl Default for Settings {
    fn default() -> Self {
        let owned = |texts: &[&str]| texts.iter().map(|&text| text.to_owned()).collect();
        let on = |names: &[&str]| names.iter().map(|&name| (name.to_owned(), true)).collect();
        let switches = Switches::AT_FIRST.map(on);
        Self {
            flags: Flag::AT_FIRST,
            choices: Choice::at_first(),
            numbers: Number::AT_FIRST,
            texts: Text::AT_FIRST.map(str::to_owned),
            lists: List::AT_FIRST.map(owned),
            made: filled(&switches, &BTreeMap::new()),
            switches,
            env: BTreeMap::new(),
            links: Links::default(),
        }
    }
}

/// The bits of the maps among `switches` and `env` that have
/// something in them.
fn filled(switches: &[BTreeMap<String, bool>], env: &BTreeMap<String, String>) -> u8 {
    let bits = switches.iter().enumerate();
    let bits = bits.filter(|(_, set)| !set.is_empty());
    let made = bits.fold(0, |made, (place, _)| made | 1 << place);
    if env.is_empty() { made } else { made | ENV }
}

impl Settings {
    /// What the settings of a folder start as when these are the
    /// settings of the session: a copy as gopls makes one, its
    /// `Options.Clone`, in which a map with nothing in it is not
    /// there.
    #[must_use]
    pub fn inherited(&self) -> Self {
        let made = filled(&self.switches, &self.env);
        Self {
            made,
            ..self.clone()
        }
    }

    /// Whether `flag` is on.
    #[must_use]
    pub const fn flag(&self, flag: Flag) -> bool {
        self.flags & flag.bit() != 0
    }

    /// The word `choice` is set to, as gopls spells it.
    #[must_use]
    pub fn choice(&self, choice: Choice) -> &'static str {
        let word = self.choices.get(choice.place());
        word.copied().unwrap_or_default()
    }

    /// What `number` is set to: nanoseconds or bytes.
    #[must_use]
    pub fn number(&self, number: Number) -> i64 {
        let set = self.numbers.get(number.place());
        set.copied().unwrap_or_default()
    }

    /// What `text` is set to.
    #[must_use]
    pub fn text(&self, text: Text) -> &str {
        self.texts.get(text.place()).map_or("", String::as_str)
    }

    /// What `list` is set to.
    #[must_use]
    pub fn list(&self, list: List) -> &[String] {
        self.lists.get(list.place()).map_or(&[], Vec::as_slice)
    }

    /// The names that `switches` turns on and off. A name that is not
    /// among them is neither.
    #[must_use]
    pub fn switches(&self, switches: Switches) -> &BTreeMap<String, bool> {
        let set = self.switches.get(switches.place());
        set.unwrap_or(&NO_SWITCHES)
    }

    /// What the settings add to the environment of the `go` command.
    #[must_use]
    pub const fn env(&self) -> &BTreeMap<String, String> {
        &self.env
    }

    /// What a hover links to.
    #[must_use]
    pub const fn links(&self) -> Links {
        self.links
    }

    /// Reads the settings in `value`, which is `null` or an object with
    /// a member for each. Of a name with dots, as an editor's own
    /// settings have them, only what follows the last dot counts.
    ///
    /// Returns the message gopls shows the user when it refuses any:
    /// `Invalid settings:` and the refusals in the order of their text.
    /// The settings that are not refused are set all the same, and some
    /// of the refused ones too: gopls takes a value under an old name
    /// and says so.
    ///
    /// gopls shows the message as an error also when every refusal is
    /// of that harmless kind, which it means to show as a warning: it
    /// compares the error with a new one of the kind, and no two are
    /// the same.
    pub fn set(&mut self, value: &Value<'_>) -> Option<String> {
        let mut refusals = match value {
            Value::Null => Vec::new(),
            Value::Object(object) => self.set_all(object),
            Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Array(_) => {
                let found = read::go_type(value);
                vec![format!(
                    "invalid options type {found} (want JSON null or object)"
                )]
            }
        };
        if refusals.is_empty() {
            return None;
        }
        refusals.sort_unstable();
        Some(format!("Invalid settings: {}", refusals.join("; ")))
    }

    /// Reads every member of `object` as a setting, and returns the
    /// refusals.
    fn set_all(&mut self, object: &Object<'_>) -> Vec<String> {
        let mut refusals = Vec::new();
        let mut seen = Vec::new();
        for (written, value) in read::members(object) {
            let name = written.rsplit('.').next().unwrap_or(written);
            if seen.contains(&name) {
                refusals.push(format!("duplicate value for {name}"));
            }
            seen.push(name);
            if let Err(refusal) = self.set_one(name, value) {
                let name = quote(name);
                refusals.push(format!("setting option {name}: {refusal}"));
            }
        }
        refusals
    }

    /// Reads `value` as the setting `name`, or says why not.
    fn set_one(&mut self, name: &str, value: &Value<'_>) -> Result<(), String> {
        let kind = table::find(name).ok_or("unexpected setting")?;
        self.read(kind, value)
    }

    /// Reads `value` as a setting of `kind`, or says why not.
    fn read(&mut self, kind: Kind, value: &Value<'_>) -> Result<(), String> {
        match kind {
            Kind::Flag(flag) => self.put_flag(flag, read::flag(value)?),
            Kind::Choice(choice) => {
                let word = read::choice(value, choice.words())?;
                put(&mut self.choices, choice.place(), word);
            }
            Kind::Span(number) => put(&mut self.numbers, number.place(), read::span(value)?),
            Kind::Size(number) => put(&mut self.numbers, number.place(), read::size(value)?),
            Kind::Text(text) => {
                let written = read::text(value)?.to_owned();
                put(&mut self.texts, text.place(), written);
            }
            Kind::List(list) => self.put_list(list, read::list(value)?),
            Kind::Switches(switches) => {
                let set = read::switches(value)?.into_iter();
                let set = set.map(|(name, on)| (name.to_owned(), on)).collect();
                self.put_switches(switches, set);
            }
            Kind::Complains(inner, complaint) => {
                self.read(*inner, value)?;
                return Err(complaint.to_owned());
            }
            Kind::Deprecated(instead) => return Err(special::deprecated(instead)),
            Kind::Ignored => {}
            Kind::Env
            | Kind::Filters
            | Kind::Templates
            | Kind::Links
            | Kind::Annotations
            | Kind::Lenses { .. }
            | Kind::Staticcheck => return special::apply(self, kind, value),
        }
        Ok(())
    }

    /// Turns `flag` on or off.
    const fn put_flag(&mut self, flag: Flag, on: bool) {
        if on {
            self.flags |= flag.bit();
        } else {
            self.flags &= !flag.bit();
        }
    }

    /// Sets `list` to `items`.
    fn put_list(&mut self, list: List, items: Vec<String>) {
        put(&mut self.lists, list.place(), items);
    }

    /// Sets `switches` to `set`, a map gopls makes for it.
    fn put_switches(&mut self, switches: Switches, set: BTreeMap<String, bool>) {
        self.made |= 1 << switches.place();
        put(&mut self.switches, switches.place(), set);
    }
}

/// Puts `value` at `place` in `all`. Every place a field names is there.
fn put<T>(all: &mut [T], place: usize, value: T) {
    if let Some(slot) = all.get_mut(place) {
        *slot = value;
    }
}
