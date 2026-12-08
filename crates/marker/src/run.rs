//! The state of one test while it runs: upstream's `markerTestRun`.

use expect::Note;
use fake::{Editor, EditorError};
use json::Value;
use protocol::{Location, Range};
use txtar::File;

use crate::archive::Test;
use crate::golden::Goldens;
use crate::locate;
use crate::outcome::Halt;

/// What `@item` says of a completion item: upstream's `completionItem`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Item {
    pub label: String,
    pub detail: String,
    /// The kind as upstream names it, such as `func`.
    pub kind: String,
    pub documentation: String,
}

impl Item {
    /// The item as Go's `%v` writes the struct.
    pub fn go_value(&self) -> String {
        let Self {
            label,
            detail,
            kind,
            documentation,
        } = self;
        format!("{{{label} {detail} {kind} {documentation}}}")
    }
}

/// What a value marker binds a name to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Bound {
    /// A place: `@loc` and `@defloc`.
    Location(Location),
    /// What a completion item should be: `@item`.
    Item(Item),
}

impl Bound {
    /// The Go type of the value.
    pub const fn go_type(&self) -> &'static str {
        match self {
            Self::Location(_) => "protocol.Location",
            Self::Item(_) => "marker.completionItem",
        }
    }

    /// The Go type that upstream reports for the value when its name is
    /// bound again. Upstream shows a place as text before it asks for the
    /// type.
    pub const fn rebound_type(&self) -> &'static str {
        match self {
            Self::Location(_) => "string",
            Self::Item(_) => self.go_type(),
        }
    }

    /// The value as Go's `%v` writes it.
    pub fn go_value(&self) -> String {
        match self {
            Self::Location(location) => locate::go_value(location),
            Self::Item(item) => item.go_value(),
        }
    }
}

/// A diagnostic the server reported and no marker has claimed yet.
#[derive(Clone, Debug)]
pub struct Diagnostic {
    pub uri: String,
    pub range: Range,
    pub message: String,
    /// The diagnostic as the server sent it.
    pub raw: Value<'static>,
}

/// A note and the file it is in.
#[derive(Clone, Copy, Debug)]
pub struct Mark<'t> {
    pub file: &'t File<'t>,
    pub note: &'t Note,
}

/// What the server answered a call with: the result, or the message of
/// its error.
pub type Answer = Result<Value<'static>, String>;

/// One test while it runs.
#[derive(Debug)]
pub struct Run<'t> {
    pub test: &'t Test<'t>,
    /// The path of the working directory.
    pub workdir: String,
    pub editor: Editor,
    /// The names that value markers have bound, in the order bound.
    pub values: Vec<(String, Bound)>,
    pub diagnostics: Vec<Diagnostic>,
    pub goldens: Goldens<'t>,
    /// Why the test fails, if it does.
    pub errors: Vec<String>,
}

impl Run<'_> {
    /// Reports that the test fails at `mark`.
    pub fn error(&mut self, mark: &Mark<'_>, message: &str) {
        let place = locate::show_mark(self, mark);
        self.errors.push(format!("{place}: {message}"));
    }

    /// What the name `id` is bound to.
    pub fn value(&self, id: &str) -> Option<&Bound> {
        let bound = self.values.iter().find(|(name, _)| name == id);
        bound.map(|(_, value)| value)
    }

    /// Calls the server. An error the server answers with is an answer;
    /// anything else that goes wrong stops the test.
    pub fn call(&mut self, method: &str, params: &Value<'_>) -> Result<Answer, Halt> {
        match self.editor.call(method, params) {
            Ok(result) => Ok(Ok(result)),
            Err(EditorError::Call { message, .. }) => Ok(Err(message.into())),
            Err(error) => Err(error.into()),
        }
    }
}
