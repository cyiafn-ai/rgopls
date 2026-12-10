//! Reading the directives off the tree: Go's `parseToFile`, `ParseWork`,
//! `File.add` and `WorkFile.add`, with or without the version fixer of the
//! `go` command.

use gounicode::{fields, lossy};

use crate::fault::{ParseError, ParseErrors};
use crate::modpath::{check_path_major, path_major};
use crate::parse::{check_size, parse};
use crate::replace;
use crate::rule::{Entry, Exclude, File, Godebug, ModVersion, Require};
use crate::tree::{FileSyntax, LineId, Pos, Run, Stmt, Text};
use crate::word::{self, Form, is_go_version, is_toolchain, lax_go_version};

/// How a file is read. The two files share most directives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A `go.mod` file.
    Mod,
    /// A `go.work` file.
    Work,
    /// A `go.mod` file for what it says to a module that requires it:
    /// Go's `ParseLax`. A statement that only a main module is asked
    /// about, or that is not known, is passed over.
    Lax,
}

/// The first word of a directive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verb {
    Go,
    Toolchain,
    Module,
    Godebug,
    Require,
    Exclude,
    Replace,
    Retract,
    Tool,
    Ignore,
    Use,
}

impl Verb {
    /// The verb that `token` is in a file of `kind`.
    fn read(token: &[u8], kind: Kind) -> Option<Self> {
        let verb = match token {
            b"go" => Self::Go,
            b"toolchain" => Self::Toolchain,
            b"module" => Self::Module,
            b"godebug" => Self::Godebug,
            b"require" => Self::Require,
            b"exclude" => Self::Exclude,
            b"replace" => Self::Replace,
            b"retract" => Self::Retract,
            b"tool" => Self::Tool,
            b"ignore" => Self::Ignore,
            b"use" => Self::Use,
            _ => return None,
        };
        let known = match kind {
            Kind::Mod => verb != Self::Use,
            Kind::Work => matches!(
                verb,
                Self::Go | Self::Toolchain | Self::Godebug | Self::Replace | Self::Use
            ),
            Kind::Lax => matches!(
                verb,
                Self::Go | Self::Module | Self::Require | Self::Retract | Self::Ignore
            ),
        };
        known.then_some(verb)
    }

    /// The word.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Go => "go",
            Self::Toolchain => "toolchain",
            Self::Module => "module",
            Self::Godebug => "godebug",
            Self::Require => "require",
            Self::Exclude => "exclude",
            Self::Replace => "replace",
            Self::Retract => "retract",
            Self::Tool => "tool",
            Self::Ignore => "ignore",
            Self::Use => "use",
        }
    }
}

/// Why a directive is wrong.
#[derive(Debug)]
pub struct Reason {
    /// The verb and module path that Go names before the message, or
    /// nothing.
    pub directive: String,
    /// Go's message.
    pub message: String,
}

impl Reason {
    /// A reason that is `message` alone.
    pub fn plain<M: Into<String>>(message: M) -> Self {
        Self {
            directive: String::new(),
            message: message.into(),
        }
    }
}

/// One directive to read: a line, or a line of a block.
#[derive(Clone, Copy, Debug)]
pub struct Site {
    /// The line.
    pub id: LineId,
    /// Where the line starts, which is where its errors are.
    pub start: Pos,
    /// The tokens after the verb.
    pub args: Run,
}

/// The directives read so far, of either kind of file.
#[derive(Debug, Default)]
pub struct Rules {
    /// What a `go.mod` file can have, and the tree.
    pub found: File,
    /// The `use` directives, which only a `go.work` file has.
    pub uses: Vec<Entry>,
    pub errors: Vec<ParseError>,
    /// Whether the versions are read as the `go` command reads them in
    /// the `go.mod` file of a main module, with its version fixer.
    pub fixer: bool,
}

/// Whether the line `id` of `file` has an `// indirect` comment, as Go's
/// `isIndirect`: the first comment after it is that word, or starts with
/// `indirect;`.
pub fn is_indirect(file: &FileSyntax, id: LineId) -> bool {
    let suffix = file.line(id).map(|line| line.comments.suffix);
    let first = suffix.and_then(|suffix| file.comments(suffix).first());
    let Some(text) = first.map(|comment| file.text(comment.token)) else {
        return false;
    };
    // The form the go command writes needs no splitting into words.
    if text == b"// indirect" {
        return true;
    }
    let mut words = fields(text.strip_prefix(b"//").unwrap_or(text));
    matches!(
        (words.next(), words.next()),
        (Some(b"indirect"), None) | (Some(b"indirect;"), Some(_))
    )
}

/// Parses `data` and reads its directives as those of a file of `kind`.
///
/// # Errors
///
/// The fault of syntax, or every directive that is wrong.
pub fn read(name: &str, data: &[u8], kind: Kind) -> Result<Rules, ParseErrors> {
    finish(name, scan(name, data, kind, false)?)
}

/// Reads the directives of the `go.mod` file `data` as [`read`] does
/// for `kind`, but with the version fixer of the `go` command, as far
/// as it asks no server: the versions of `require`, `exclude` and
/// `replace` directives pass its checks first, see
/// [`replace::fix_version`], and its `retract` directives are held to
/// its module path, see [`replace::fix_retracts`].
///
/// # Errors
///
/// The fault of syntax, or every directive that is wrong.
pub fn read_main(name: &str, data: &[u8], kind: Kind) -> Result<Rules, ParseErrors> {
    let mut rules = scan(name, data, kind, true)?;
    replace::fix_retracts(&mut rules);
    finish(name, rules)
}

/// The tree of the file and what its statements say, with the errors
/// of the directives kept in the rules.
fn scan(name: &str, data: &[u8], kind: Kind, fixer: bool) -> Result<Rules, ParseErrors> {
    let mut rules = Rules {
        fixer,
        ..Rules::default()
    };
    rules.found.syntax = parse(name, data)?;
    for index in 0..rules.found.syntax.stmts.len() {
        rules.statement(index, kind);
    }
    Ok(rules)
}

/// The rules when no directive was wrong.
fn finish(name: &str, rules: Rules) -> Result<Rules, ParseErrors> {
    if !rules.errors.is_empty() {
        return Err(ParseErrors::new(rules.errors));
    }
    // Rewritten tokens are after the file, and must fit the tree too.
    check_size(name, rules.found.syntax.bytes.len())?;
    Ok(rules)
}

impl Rules {
    /// Reads the statement `index`.
    fn statement(&mut self, index: usize, kind: Kind) {
        let (start, head, lines) = match self.found.syntax.stmts.get(index) {
            Some(Stmt::Line(line)) => (line.start, line.tokens, None),
            Some(Stmt::Block(block)) => (block.start, block.tokens, Some(block.lines.len())),
            Some(Stmt::Comments(_)) | None => return,
        };
        let verb = Verb::read(
            self.found.syntax.text(self.found.syntax.token(head.at(0))),
            kind,
        );
        let Some(lines) = lines else {
            let id = LineId::alone(index);
            let args = head.skip(1);
            return match verb {
                Some(verb) => self.add(verb, Site { id, start, args }, kind),
                None if kind == Kind::Lax => (),
                None => self.fail(start, &Reason::plain(self.unknown("directive", head, 1))),
            };
        };
        let heads_block = !matches!(verb, None | Some(Verb::Go | Verb::Toolchain));
        let Some(verb) = verb.filter(|_| heads_block && head.len() == 1) else {
            if kind != Kind::Lax {
                let message = self.unknown("block type", head, head.len());
                self.fail(start, &Reason::plain(message));
            }
            return;
        };
        for line in 0..lines {
            let id = LineId::in_block(index, line);
            if let Some(&found) = self.found.syntax.line(id) {
                let (start, args) = (found.start, found.tokens);
                self.add(verb, Site { id, start, args }, kind);
            }
        }
    }

    /// Go's message for a line or a block whose verb is not one, which
    /// names the first `named` tokens of `head`.
    fn unknown(&self, what: &str, head: Run, named: usize) -> String {
        let tokens = self.found.syntax.tokens(head).iter().take(named);
        let words: Vec<&[u8]> = tokens.map(|&token| self.found.syntax.text(token)).collect();
        format!("unknown {what}: {}", lossy(&words.join(&b' ')))
    }

    /// Records an error at the start of a line or a block.
    pub fn fail(&mut self, start: Pos, reason: &Reason) {
        let pos = self.found.syntax.position(start);
        let error = ParseError::new(self.found.syntax.name(), pos, &reason.message);
        self.errors.push(error.about(&reason.directive));
    }

    /// Reads one directive of a file of `kind`, as Go's `add`.
    fn add(&mut self, verb: Verb, site: Site, kind: Kind) {
        let done = match verb {
            Verb::Go | Verb::Toolchain => self.format_line(verb, site, kind),
            Verb::Module => self.module(site),
            Verb::Godebug => self.godebug(site),
            Verb::Require | Verb::Exclude => self.requirement(verb, site),
            Verb::Replace => replace::replace(self, site),
            Verb::Retract => replace::retract(self, site, kind),
            Verb::Tool | Verb::Ignore | Verb::Use => self.path_line(verb, site),
        };
        if let Err(reason) = done {
            self.fail(site.start, &reason);
        }
    }

    /// The token that is the only argument, when there is exactly one:
    /// where it is in the token list.
    fn only(args: Run) -> Option<usize> {
        args.first().filter(|_| args.len() == 1)
    }

    /// The bytes of the token at `index` of the token list.
    pub fn token_text(&self, index: usize) -> &[u8] {
        self.found.syntax.text(self.found.syntax.token(index))
    }

    /// A `go` or `toolchain` line: one argument in the right form, once.
    /// The lax reading of a `go` line takes the start of a version that
    /// is not in that form, see [`lax_go_version`], and the line then
    /// says that much.
    fn format_line(&mut self, verb: Verb, site: Site, kind: Kind) -> Result<(), Reason> {
        let (name, go) = (verb.name(), verb == Verb::Go);
        let taken = if go {
            self.found.go
        } else {
            self.found.toolchain
        };
        if taken.is_some() {
            return Err(Reason::plain(format!("repeated {name} statement")));
        }
        let Some(index) = Self::only(site.args) else {
            let message = format!("{name} directive expects exactly one argument");
            return Err(Reason::plain(message));
        };
        let (text, whole) = (self.token_text(index), self.found.syntax.token(index));
        let (fits, form) = if go {
            (is_go_version(text), "1.23.0")
        } else {
            (is_toolchain(text), "go1.23.0 or default")
        };
        // The lax reading has no `toolchain` lines.
        let lax = || lax_go_version(text).filter(|_| kind == Kind::Lax);
        let value = if fits {
            Some(whole)
        } else {
            lax().map(|(from, to)| whole.part(from, to))
        };
        let Some(value) = value else {
            let text = lossy(text);
            let message = format!("invalid {name} version '{text}': must match format {form}");
            return Err(Reason::plain(message));
        };
        // Go writes the version it took into the line.
        self.found.syntax.set_token(index, value);
        let entry = Some(Entry {
            value,
            syntax: site.id,
        });
        if go {
            self.found.go = entry;
        } else {
            self.found.toolchain = entry;
        }
        Ok(())
    }

    /// A `module` line. A second one is an error even after a first one
    /// that had no path, as in Go.
    fn module(&mut self, site: Site) -> Result<(), Reason> {
        if self.found.module.is_some() {
            return Err(Reason::plain("repeated module statement"));
        }
        let syntax = site.id;
        let value = Text::default();
        self.found.module = Some(Entry { value, syntax });
        let index =
            Self::only(site.args).ok_or_else(|| Reason::plain("usage: module module/path"))?;
        let value = self.string(index)?;
        self.found.module = Some(Entry { value, syntax });
        Ok(())
    }

    /// A `godebug key=value` line.
    fn godebug(&mut self, site: Site) -> Result<(), Reason> {
        let usage = || Reason::plain("usage: godebug key=value");
        let index = Self::only(site.args).ok_or_else(usage)?;
        let (token, text) = (self.found.syntax.token(index), self.token_text(index));
        if text.iter().any(|byte| b"\"`',".contains(byte)) {
            return Err(usage());
        }
        let cut = text
            .iter()
            .position(|&byte| byte == b'=')
            .ok_or_else(usage)?;
        self.found.godebugs.push(Godebug {
            key: token.part(0, cut),
            value: token.part(cut + 1, token.len()),
            syntax: site.id,
        });
        Ok(())
    }

    /// A `require` or `exclude` line: a module path and a version.
    fn requirement(&mut self, verb: Verb, site: Site) -> Result<(), Reason> {
        if site.args.len() != 2 {
            let message = format!("usage: {} module/path v1.2.3", verb.name());
            return Err(Reason::plain(message));
        }
        let path = self.string(site.args.at(0))?;
        let version = self.version(verb, path, site.args.at(1), true)?;
        if path_major(self.found.syntax.text(path)).is_none() {
            return Err(Reason::plain("invalid module path"));
        }
        self.check_major(verb, path, version)?;
        let (module, syntax) = (ModVersion { path, version }, site.id);
        if verb == Verb::Require {
            let indirect = is_indirect(&self.found.syntax, syntax);
            self.found.requires.push(Require {
                module,
                indirect,
                syntax,
            });
        } else {
            self.found.excludes.push(Exclude { module, syntax });
        }
        Ok(())
    }

    /// A `tool`, `ignore` or `use` line: one path.
    fn path_line(&mut self, verb: Verb, site: Site) -> Result<(), Reason> {
        let Some(index) = Self::only(site.args) else {
            let name = verb.name();
            return Err(Reason::plain(if verb == Verb::Use {
                "usage: use local/dir".to_owned()
            } else {
                format!("{name} directive expects exactly one argument")
            }));
        };
        let entry = Entry {
            value: self.string(index)?,
            syntax: site.id,
        };
        let list = if verb == Verb::Tool {
            &mut self.found.tools
        } else if verb == Verb::Ignore {
            &mut self.found.ignores
        } else {
            &mut self.uses
        };
        list.push(entry);
        Ok(())
    }

    /// Reads a token as a string, with Go's message when it is not one.
    pub fn string(&mut self, index: usize) -> Result<Text, Reason> {
        let read = word::string(&mut self.found.syntax, index);
        read.map_err(|reason| Reason::plain(format!("invalid quoted string: {reason}")))
    }

    /// Reads a token as the version of the module at `path`, with Go's
    /// message when it is not one: the verb and the path go before it.
    pub fn version(
        &mut self,
        verb: Verb,
        path: Text,
        index: usize,
        canonical: bool,
    ) -> Result<Text, Reason> {
        let form = match (canonical, self.fixer) {
            (false, _) => Form::Written,
            (true, false) => Form::Full,
            (true, true) => Form::Fixed(path),
        };
        let read = word::version(&mut self.found.syntax, index, form);
        read.map_err(|invalid| Reason::plain(format!("{}{invalid}", self.directive(verb, path))))
    }

    /// What Go puts before a message about the module at `path`.
    pub fn directive(&self, verb: Verb, path: Text) -> String {
        let (name, path) = (verb.name(), self.found.syntax.text(path));
        if path.is_empty() {
            format!("{name}: ")
        } else {
            format!("{name} {}: ", lossy(path))
        }
    }

    /// Checks that `version` has the major version that `path` ends in.
    pub fn check_major(&self, verb: Verb, path: Text, version: Text) -> Result<(), Reason> {
        let major = path_major(self.found.syntax.text(path)).unwrap_or_default();
        let version = str::from_utf8(self.found.syntax.text(version)).unwrap_or_default();
        check_path_major(version, major).map_err(|invalid| Reason {
            directive: self.directive(verb, path),
            message: invalid.to_string(),
        })
    }
}
