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

/// What `@hiloc` says of a highlight: a `DocumentHighlight` of the
/// protocol.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Highlight {
    pub range: Range,
    /// 1 for text, 2 for a read and 3 for a write.
    pub kind: u32,
}

impl Highlight {
    /// The highlight as Go's `%v` writes the struct.
    pub fn go_value(&self) -> String {
        let kind = match self.kind {
            1 => "Text".to_owned(),
            2 => "Read".to_owned(),
            3 => "Write".to_owned(),
            other => format!("DocumentHighlightKind({other})"),
        };
        format!("{{{} {kind}}}", locate::go_range(self.range))
    }
}

/// What `@target` says the server resolves a name to: a `TargetMatch` of
/// gopls's commands.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Target {
    /// The path of the package.
    pub package: String,
    pub name: String,
    pub location: Location,
}

impl Target {
    /// The target as Go's `%v` writes the struct.
    pub fn go_value(&self) -> String {
        let Self {
            package,
            name,
            location,
        } = self;
        format!("{{{package} {name} {}}}", locate::go_value(location))
    }
}

/// What a value marker binds a name to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Bound {
    /// A place: `@loc` and `@defloc`.
    Location(Location),
    /// What a completion item should be: `@item`.
    Item(Item),
    /// What a highlight should be: `@hiloc`.
    Highlight(Highlight),
    /// What a name should resolve to: `@target`.
    Target(Target),
}

impl Bound {
    /// The Go type of the value.
    pub const fn go_type(&self) -> &'static str {
        match self {
            Self::Location(_) => "protocol.Location",
            Self::Item(_) => "marker.completionItem",
            Self::Highlight(_) => "protocol.DocumentHighlight",
            Self::Target(_) => "command.TargetMatch",
        }
    }

    /// The completion item, when the value is one.
    pub const fn item(&self) -> Option<&Item> {
        if let Self::Item(item) = self {
            return Some(item);
        }
        None
    }

    /// The highlight, when the value is one.
    pub const fn highlight(&self) -> Option<&Highlight> {
        if let Self::Highlight(highlight) = self {
            return Some(highlight);
        }
        None
    }

    /// The target, when the value is one.
    pub const fn target(&self) -> Option<&Target> {
        if let Self::Target(target) = self {
            return Some(target);
        }
        None
    }

    /// The Go type that upstream reports for the value when its name is
    /// bound again. Upstream shows a place as text before it asks for the
    /// type.
    pub const fn rebound_type(&self) -> &'static str {
        match self {
            Self::Location(_) => "string",
            Self::Item(_) | Self::Highlight(_) | Self::Target(_) => self.go_type(),
        }
    }

    /// The value as Go's `%v` writes it.
    pub fn go_value(&self) -> String {
        match self {
            Self::Location(location) => locate::go_value(location),
            Self::Item(item) => item.go_value(),
            Self::Highlight(highlight) => highlight.go_value(),
            Self::Target(target) => target.go_value(),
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
    /// The session with the server's MCP tools, in a test that asks for
    /// one: upstream's `MCPSession`.
    pub tools: Option<mcp::Session>,
    /// The names that value markers have bound, in the order bound.
    pub values: Vec<(String, Bound)>,
    pub diagnostics: Vec<Diagnostic>,
    /// The notes that are no markers and that no marker has used yet:
    /// upstream's `extraNotes`.
    pub extra: Vec<Mark<'t>>,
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
