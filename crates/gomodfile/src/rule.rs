//! The directives of a file as values: Go's `File` and `WorkFile`.

use gounicode::trim_space;

use crate::amend::{self, Conflict, ModuleAt, Requirement};
use crate::collect::{self, Kind};
use crate::fault::ParseErrors;
use crate::replace::has_asked_retract;
use crate::tree::{FileSyntax, LineId, Text};

/// A directive with one value: the module path of `module`, the version
/// of `go`, the name of `toolchain`, the path of `tool`, `ignore` or
/// `use`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    /// The value, unquoted.
    pub value: Text,
    /// The line it was read from.
    pub syntax: LineId,
}

/// A module at a version, as Go's `module.Version`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ModVersion {
    /// The module path, unquoted.
    pub path: Text,
    /// The version in full, or nothing where a directive names none.
    pub version: Text,
}

/// A `godebug key=value` directive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Godebug {
    /// What is before the first `=`.
    pub key: Text,
    /// What is after it.
    pub value: Text,
    /// The line it was read from.
    pub syntax: LineId,
}

/// A `require` directive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Require {
    /// The module and the least version of it.
    pub module: ModVersion,
    /// Whether the line ends in an `// indirect` comment.
    pub indirect: bool,
    /// The line it was read from.
    pub syntax: LineId,
}

/// An `exclude` directive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Exclude {
    /// The module version to leave out.
    pub module: ModVersion,
    /// The line it was read from.
    pub syntax: LineId,
}

/// A `replace` directive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Replace {
    /// What is replaced: a module, at one version or at all of them.
    pub old: ModVersion,
    /// What replaces it: a module version, or a directory with no
    /// version.
    pub new: ModVersion,
    /// The line it was read from.
    pub syntax: LineId,
}

/// A `retract` directive. Go does not check or complete its versions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Retract {
    /// The lowest version retracted.
    pub low: Text,
    /// The highest version retracted, which is `low` for a single one.
    pub high: Text,
    /// The line it was read from.
    pub syntax: LineId,
}

/// A `go.mod` file: its directives, and the tree they were read from.
///
/// Every [`Text`] here is read with [`FileSyntax::text`] of `syntax`,
/// and every [`LineId`] with [`FileSyntax::line`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct File {
    /// The `module` directive and the module path.
    pub module: Option<Entry>,
    /// The `go` directive and the Go version.
    pub go: Option<Entry>,
    /// The `toolchain` directive and the toolchain name.
    pub toolchain: Option<Entry>,
    /// The `godebug` directives.
    pub godebugs: Vec<Godebug>,
    /// The `require` directives.
    pub requires: Vec<Require>,
    /// The `exclude` directives.
    pub excludes: Vec<Exclude>,
    /// The `replace` directives.
    pub replaces: Vec<Replace>,
    /// The `retract` directives.
    pub retracts: Vec<Retract>,
    /// The `tool` directives and their package paths.
    pub tools: Vec<Entry>,
    /// The `ignore` directives and their paths.
    pub ignores: Vec<Entry>,
    /// The tree. Reading the directives rewrote some of its tokens: a
    /// path lost the quotes it did not need, a version is in full.
    pub syntax: FileSyntax,
}

impl File {
    /// Reads a `go.mod` file, as Go's `modfile.Parse` with no version
    /// fixer. `name` is only for messages.
    ///
    /// # Errors
    ///
    /// The fault of syntax, or every directive that is wrong, each with
    /// Go's message at the start of its line.
    pub fn parse(name: &str, data: &[u8]) -> Result<Self, ParseErrors> {
        collect::read(name, data, Kind::Mod).map(|rules| rules.found)
    }

    /// Reads the `go.mod` file of a main module as the `go` command
    /// reads it for a build: as [`Self::parse`], and then with every
    /// `retract` directive held to the module path. Such a directive
    /// needs a `module` directive, and a version of it that is written
    /// in full must have the major version that the module path ends
    /// in. The `go` command asks a server about any other version, see
    /// [`Self::asks_about_retract`].
    ///
    /// # Errors
    ///
    /// As [`Self::parse`], with the errors of the `retract` directives
    /// after the others.
    pub fn parse_main(name: &str, data: &[u8]) -> Result<Self, ParseErrors> {
        collect::read_main(name, data, Kind::Mod).map(|rules| rules.found)
    }

    /// Reads a `go.mod` file for what it says to a module that
    /// requires it, as Go's `modfile.ParseLax` with no version fixer.
    /// Only the `module`, `go`, `require`, `retract` and `ignore`
    /// directives are read. Every other line or block is passed over,
    /// known or not, and so is a `retract` directive whose versions
    /// do not read. A Go version that is not in the form of the `go`
    /// directive counts as the two numbers it starts with: `1.21` for
    /// `1.21.0-rc1`.
    ///
    /// # Errors
    ///
    /// As [`Self::parse`], for the directives that are read.
    pub fn parse_lax(name: &str, data: &[u8]) -> Result<Self, ParseErrors> {
        collect::read(name, data, Kind::Lax).map(|rules| rules.found)
    }

    /// Reads the `go.mod` file of a main module as [`Self::parse_lax`],
    /// with every `retract` directive held to the module path as
    /// [`Self::parse_main`] holds it. The `go` command reads a file
    /// that way when [`Self::parse_main`] fails, to see whether the
    /// file is for a newer Go, which it says in place of the errors.
    ///
    /// # Errors
    ///
    /// As [`Self::parse_lax`], with the errors of the `retract`
    /// directives after the others.
    pub fn parse_main_lax(name: &str, data: &[u8]) -> Result<Self, ParseErrors> {
        collect::read_main(name, data, Kind::Lax).map(|rules| rules.found)
    }

    /// Whether a `retract` directive names a version that is not
    /// written in full. The `go` command that reads the file for a
    /// build asks a server what version that is.
    #[must_use]
    pub fn asks_about_retract(&self) -> bool {
        has_asked_retract(self)
    }

    /// Why the module is deprecated, as Go's `Module.Deprecated`: the
    /// paragraph of the comments of the `module` directive that starts
    /// with `Deprecated:`, without that word. Empty when there is none.
    #[must_use]
    pub fn deprecated(&self) -> Vec<u8> {
        let comment = self.module.map(|module| self.comment(module.syntax));
        comment.map_or_else(Vec::new, |text| deprecation(&text).to_vec())
    }

    /// The comments of a directive as one text, as Go's `Rationale` of a
    /// `retract` directive: each comment without its `//` and the space
    /// around it, one to a line. A line of a block with no comments of its
    /// own has those of the block.
    #[must_use]
    pub fn comment(&self, syntax: LineId) -> Vec<u8> {
        let file = &self.syntax;
        let Some(line) = file.line(syntax) else {
            return Vec::new();
        };
        let own = line.comments;
        let bare = own.before.is_empty() && own.suffix.is_empty();
        let block = file.block(syntax).filter(|_| bare);
        let comments = block.map_or(own, |block| block.comments);
        let before = file.comments(comments.before).iter();
        let bodies = before
            .chain(file.comments(comments.suffix))
            .filter_map(|comment| file.text(comment.token).strip_prefix(b"//"));
        let lines: Vec<&[u8]> = bodies.map(trim_space).collect();
        lines.join(&b'\n')
    }

    /// Removes every requirement of the module at `path`, as Go's
    /// `DropRequire`. The lines stay in the tree, empty, until
    /// [`Self::cleanup`].
    ///
    /// ```
    /// let mut file = gomodfile::File::parse("go.mod", b"module m\n\nrequire (\n\ta v1.0.0\n\tb v1.0.0\n)\n").unwrap();
    /// file.drop_require(b"a");
    /// file.cleanup();
    /// assert_eq!(gomodfile::format(&file.syntax), b"module m\n\nrequire b v1.0.0\n");
    /// ```
    pub fn drop_require(&mut self, path: &[u8]) {
        amend::drop_require(self, path);
    }

    /// Replaces the module `old`, at its version or at every version
    /// when that is empty, with `new`, as Go's `AddReplace`. The first
    /// replacement of `old` that is there is rewritten and the others
    /// are removed. With none there, a line is added.
    pub fn add_replace(&mut self, old: ModuleAt<'_>, new: ModuleAt<'_>) {
        amend::add_replace(self, old, new);
    }

    /// Makes the requirements those of `wanted`, as Go's `SetRequire`.
    /// The first requirement of each path that is there keeps its line
    /// and what its comment says, apart from `// indirect`. The others
    /// are removed, new ones are added to the last `require` statement,
    /// and the lines of every block are sorted.
    ///
    /// # Errors
    ///
    /// Two versions of one path in `wanted`, which Go panics on. The
    /// file is then as it was.
    pub fn set_require(&mut self, wanted: &[Requirement<'_>]) -> Result<(), Conflict> {
        amend::set_require(self, wanted)
    }

    /// Drops what the edits left empty, as Go's `Cleanup`: the lines of
    /// removed directives, a block with no line left, and the
    /// parentheses of a block with one line left.
    pub fn cleanup(&mut self) {
        amend::cleanup(self);
    }
}

/// The message of the first paragraph of `text` that starts with
/// `Deprecated:`, as the expression in Go's `parseDeprecation` finds it.
fn deprecation(text: &[u8]) -> &[u8] {
    const MARK: &[u8] = b"\n\nDeprecated:";
    let find = |text: &[u8], mark: &[u8]| text.windows(mark.len()).position(|part| part == mark);
    let at_start = text.strip_prefix(MARK.get(2..).unwrap_or_default());
    let found = at_start.or_else(|| {
        let at = find(text, MARK)?;
        text.get(at + MARK.len()..)
    });
    let Some(after) = found else {
        return b"";
    };
    let spaces = after.iter().take_while(|&&byte| byte == b' ').count();
    let message = after.get(spaces..).unwrap_or_default();
    let end = find(message, b"\n\n").unwrap_or(message.len());
    message.get(..end).unwrap_or_default()
}

/// A `go.work` file: its directives, and the tree they were read from,
/// as [`File`] has them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WorkFile {
    /// The `go` directive and the Go version.
    pub go: Option<Entry>,
    /// The `toolchain` directive and the toolchain name.
    pub toolchain: Option<Entry>,
    /// The `godebug` directives.
    pub godebugs: Vec<Godebug>,
    /// The `use` directives and their directories.
    pub uses: Vec<Entry>,
    /// The `replace` directives.
    pub replaces: Vec<Replace>,
    /// The tree, with tokens rewritten as in a [`File`].
    pub syntax: FileSyntax,
}

impl WorkFile {
    /// Reads a `go.work` file, as Go's `modfile.ParseWork` with no
    /// version fixer. `name` is only for messages.
    ///
    /// # Errors
    ///
    /// The fault of syntax, or every directive that is wrong, each with
    /// Go's message at the start of its line.
    pub fn parse(name: &str, data: &[u8]) -> Result<Self, ParseErrors> {
        let rules = collect::read(name, data, Kind::Work)?;
        let found = rules.found;
        Ok(Self {
            go: found.go,
            toolchain: found.toolchain,
            godebugs: found.godebugs,
            uses: rules.uses,
            replaces: found.replaces,
            syntax: found.syntax,
        })
    }
}
