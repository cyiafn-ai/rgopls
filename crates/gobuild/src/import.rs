//! A directory to a package: Go's `ImportDir`, in the two ways the `go`
//! command has of doing it.
//!
//! `go list` reads a directory with `go/build` when a file in it changed
//! in the last two seconds, and otherwise through its module index,
//! `cmd/go/internal/modindex`. The two are meant to agree and do for
//! sound packages. They differ for broken ones, and [`Flavour`] says
//! which to follow.

use std::ops::ControlFlow;

use gosyntax::literal::{quote_bytes, unquote_bytes};

use super::cgo;
use super::context::Context;
use super::gofile::{GoFile, Located, Place, Wrong};
use super::header::{Unread, wrong_go_build};
use super::list::{Declared, Kind, List, Part};
use super::package::{
    Clash, DebugLine, Declaration, Fault, Listed, Package, Position, SyntaxError,
};
use super::scan::{Scanned, Top};

/// Which of Go's two readers of a directory to follow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flavour {
    /// `go/build`. A file that the build leaves out by its name is not
    /// looked at, so nothing in it can be wrong.
    Build,
    /// The module index of the `go` command. Every Go file is read, and
    /// a file with a wrong `//go:build` line ends the reading of the
    /// directory.
    Index,
}

/// What the build makes of one file.
enum Verdict<'a> {
    /// The file is not listed.
    Skip,
    /// The file is not for this build.
    Ignored,
    /// The file is a source of the package. A file whose top was not read
    /// has no top here.
    Source(Option<&'a Top>),
}

/// A declaration of a file, before the package sorts them.
struct Found<'a> {
    declared: Declared,
    part: Part,
    located: &'a Located,
    /// Where the file is among the files of the package.
    file: usize,
}

/// A package while its files are judged one by one.
struct Importing<'a> {
    context: &'a Context,
    flavour: Flavour,
    /// Whether the import comments of the package clauses are read:
    /// Go's `ImportComment`.
    reads_comments: bool,
    /// Whether every file counts whatever its name and its build
    /// constraint say: Go's `UseAllFiles`.
    takes_all: bool,
    package: Package,
    /// The file that gave the package its name.
    first_file: &'a str,
    /// The file that gave the package its import comment.
    first_comment_file: &'a str,
    found: Vec<Found<'a>>,
}

impl<'a> Importing<'a> {
    /// The path of the file `name` of the directory.
    fn path(&self, name: &str) -> String {
        self.package.path(name)
    }

    /// Go's position for `place` in the file `name`.
    fn position(&self, name: &str, place: &Place) -> Position {
        self.package.position_in(name, place)
    }

    /// Marks the file `name` invalid: Go's `badGoFile`. The first fault
    /// of a directory is the one it keeps.
    fn bad(&mut self, name: &str, fault: Fault) {
        let _: &mut Fault = self.package.fault.get_or_insert(fault);
        let invalid = Listed {
            list: List::InvalidGo,
            name: name.into(),
        };
        if self.package.files.last() != Some(&invalid) {
            self.package.files.push(invalid);
        }
    }

    /// Puts the file `name` on `list`.
    fn list(&mut self, list: List, name: &str) {
        self.package.files.push(Listed {
            list,
            name: name.into(),
        });
    }

    fn bad_text(&mut self, name: &str, text: String) {
        self.bad(name, Fault::Other(text.into()));
    }

    /// Marks the file `name` invalid if it is a Go file that does not
    /// parse.
    fn bad_syntax(&mut self, name: &str, go: Option<&GoFile>) {
        let fault = match go.map_or(&Wrong::Nothing, |go| &go.wrong) {
            Wrong::Nothing => return,
            Wrong::Syntax(errors) => {
                let error = |located: &Located| SyntaxError {
                    at: self.position(name, &located.place),
                    message: located.text.clone(),
                };
                let mut errors: Vec<SyntaxError> = errors.iter().map(error).collect();
                // The order of Go's `scanner.ErrorList.Sort`.
                errors.sort_by(|one, other| one.sort_key().cmp(&other.sort_key()));
                Fault::Syntax(errors)
            }
            Wrong::ImportPath(located) => {
                let at = self.position(name, &located.place);
                Fault::Other(format!("{at}: {}", located.text).into())
            }
        };
        self.bad(name, fault);
    }

    /// Whether `go/build` takes `file`.
    fn judge_build(&mut self, file: &'a Scanned) -> Verdict<'a> {
        let name = &*file.name;
        if !self.takes_all && !self.context.good_os_arch_file(name) {
            return Verdict::Ignored;
        }
        let is_go = file.kind == Kind::Go;
        let top = match &file.top {
            Ok(top) => top,
            Err(unread) if is_go => {
                self.bad_text(name, unread.message(&self.package.dir, name));
                return Verdict::Skip;
            }
            // Go has read enough of a file with a NUL byte to list it.
            Err(Unread::Nul | Unread::Syntax) => return Verdict::Source(None),
            Err(_) => return Verdict::Ignored,
        };
        match &top.header.constraint {
            Ok(None) => Verdict::Source(Some(top)),
            Ok(Some(constraint)) if self.takes_all || self.context.eval(constraint) => {
                Verdict::Source(Some(top))
            }
            Err(wrong) if is_go => {
                self.bad_text(name, wrong_go_build(name, wrong));
                Verdict::Skip
            }
            Ok(Some(_)) | Err(_) => Verdict::Ignored,
        }
    }

    /// Whether the module index takes `file`. A break ends the reading of
    /// the directory.
    fn judge_index(&mut self, file: &'a Scanned) -> ControlFlow<(), Verdict<'a>> {
        let name = &*file.name;
        let top = file.top.as_ref().ok();
        if file.kind == Kind::Go {
            match &file.top {
                Ok(top) => self.bad_syntax(name, top.go.as_deref()),
                Err(unread) => {
                    self.bad_text(name, unread.message(&self.package.dir, name));
                    return ControlFlow::Continue(Verdict::Skip);
                }
            }
        }
        if !self.context.good_os_arch_file(name) {
            return ControlFlow::Continue(Verdict::Ignored);
        }
        let holds = match top.map(|top| &top.header.constraint) {
            None | Some(Ok(None)) => true,
            Some(Ok(Some(constraint))) => self.context.eval(constraint),
            Some(Err(wrong)) => {
                self.package.fault = Some(Fault::Other(wrong_go_build(name, wrong).into()));
                return ControlFlow::Break(());
            }
        };
        ControlFlow::Continue(if holds {
            Verdict::Source(top)
        } else {
            Verdict::Ignored
        })
    }

    /// Gives the package its name from a file in `package`, or marks the
    /// file invalid when the package has another name.
    fn name(&mut self, name: &'a str, package: &str) {
        if self.package.name.is_empty() {
            self.package.name = package.into();
            self.first_file = name;
        } else if *self.package.name != *package {
            let clash = Clash {
                dir: self.package.dir.clone(),
                packages: [self.package.name.clone(), package.into()],
                files: [self.first_file.into(), name.into()],
            };
            self.bad(name, Fault::MultiplePackages(Box::new(clash)));
        }
    }

    /// Takes the import comment of the file `name`, or marks the file
    /// invalid when the comment is no path or not the one of an earlier
    /// file. Go says of every such comment that it is on line 1.
    fn import_comment(&mut self, name: &'a str, go: &GoFile) {
        let Some(written) = &go.import_comment else {
            return;
        };
        let Ok(comment) = unquote_bytes(written) else {
            let path = self.path(name);
            self.bad_text(name, format!("{path}:1: cannot parse import comment"));
            return;
        };
        let Some(known) = &self.package.import_comment else {
            // An empty path is no comment for a later file to differ from.
            self.package.import_comment = (!comment.is_empty()).then(|| comment.into());
            self.first_comment_file = name;
            return;
        };
        if **known != *comment {
            let text = format!(
                "found import comments {} ({}) and {} ({name}) in {}",
                quote_bytes(known),
                self.first_comment_file,
                quote_bytes(&comment),
                self.package.dir
            );
            self.bad_text(name, text);
        }
    }

    /// Whether the file `name` uses cgo: it imports `C` and is no test.
    /// A test that does is invalid, and so is a file with a wrong `#cgo`
    /// line.
    fn cgo(&mut self, name: &str, go: &GoFile, is_test: bool) -> bool {
        if !go.imports.iter().any(|import| &*import.text == "C") {
            return false;
        }
        let trimmed = self.flavour == Flavour::Index;
        let shown = if trimmed {
            name.to_owned()
        } else {
            self.path(name)
        };
        if is_test {
            self.bad_text(name, format!("use of cgo in test {shown} not supported"));
            return false;
        }
        let lines = go.cgo.iter().map(|line| &**line);
        if let Err(fault) = cgo::check(self.context, &self.package.dir, lines, trimmed) {
            self.bad_text(name, fault.message(&shown));
        }
        true
    }

    /// Lists a Go file that is for this build.
    fn go_file(&mut self, name: &'a str, top: &'a Top, go: &'a GoFile) {
        let is_test = name.ends_with("_test.go");
        let binary_only = top.header.binary_only && !is_test;
        if self.flavour == Flavour::Build {
            self.package.binary_only |= binary_only;
            self.bad_syntax(name, Some(go));
        }
        if &*go.package == "documentation" {
            self.list(List::IgnoredGo, name);
            return;
        }
        let external = go.package.strip_suffix("_test");
        let external = external.filter(|_| is_test && self.package.name != go.package);
        self.package.binary_only |= binary_only;
        self.name(name, external.unwrap_or(&go.package));
        if self.reads_comments {
            self.import_comment(name, go);
        }
        let is_cgo = self.cgo(name, go, is_test);
        let (list, part) = if is_cgo && !self.context.cgo_enabled {
            (List::IgnoredGo, None)
        } else if is_cgo {
            (List::Cgo, Some(Part::Package))
        } else if external.is_some() {
            (List::XTestGo, Some(Part::XTest))
        } else if is_test {
            (List::TestGo, Some(Part::Test))
        } else {
            (List::Go, Some(Part::Package))
        };
        let file = self.package.files.len();
        self.list(list, name);
        let Some(part) = part else {
            return;
        };
        for line in &go.debug_lines {
            let position = self.package.position_in(name, &line.place);
            self.package.debug_lines.push(DebugLine {
                part,
                text: line.text.clone(),
                position,
            });
        }
        let imports = go.imports.iter().map(|located| (Declared::Import, located));
        let embeds = go.embeds.iter().map(|located| (Declared::Embed, located));
        self.found
            .extend(imports.chain(embeds).map(|(declared, located)| Found {
                declared,
                part,
                located,
                file,
            }));
    }

    /// Judges one file and lists it.
    fn file(&mut self, file: &'a Scanned) -> ControlFlow<()> {
        let verdict = match self.flavour {
            Flavour::Build => self.judge_build(file),
            Flavour::Index => self.judge_index(file)?,
        };
        let name = &*file.name;
        let list = match (verdict, file.kind) {
            (Verdict::Skip, _) => return ControlFlow::Continue(()),
            (Verdict::Ignored, Kind::Go) => List::IgnoredGo,
            (Verdict::Ignored, _) => List::IgnoredOther,
            (Verdict::Source(top), Kind::Go) => {
                if let Some(top) = top
                    && let Some(go) = &top.go
                {
                    self.go_file(name, top, go);
                }
                return ControlFlow::Continue(());
            }
            (Verdict::Source(_), Kind::Syso) => List::Syso,
            // Whether these are sources is known once every file is seen.
            (Verdict::Source(_), Kind::CgoAssembly) => List::S,
            (Verdict::Source(_), Kind::Other(list)) => list,
        };
        self.list(list, name);
        ControlFlow::Continue(())
    }

    /// Sorts what the files declare, and keeps the first place of each.
    fn declarations(&self) -> Vec<Declaration> {
        let mut found: Vec<&Found<'_>> = self.found.iter().collect();
        // The sort is stable, so the first of equal ones stays first.
        found.sort_by_key(|found| (found.declared, found.part, &*found.located.text));
        found.dedup_by_key(|found| (found.declared, found.part, &*found.located.text));
        let declaration = |found: &&Found<'_>| Declaration {
            declared: found.declared,
            part: found.part,
            text: found.located.text.clone(),
            file: found.file,
            place: found.located.place.clone(),
        };
        found.iter().map(declaration).collect()
    }

    /// What is left to do once every file is listed.
    fn finish(mut self) -> Package {
        self.package.declarations = self.declarations();
        let mut package = self.package;
        if package.listed(List::Cgo).next().is_none() {
            // Assembly for the C compiler is no source without cgo.
            let assembly = package
                .files
                .iter_mut()
                .filter(|listed| is_cgo_assembly(listed));
            assembly.for_each(|listed| listed.list = List::IgnoredOther);
        }
        let is_go = |listed: &Listed| {
            let go = [List::Go, List::Cgo, List::TestGo, List::XTestGo];
            go.contains(&listed.list)
        };
        if package.fault.is_none() && !package.files.iter().any(is_go) {
            package.fault = Some(Fault::NoGo(package.dir.clone()));
        }
        package
    }
}

/// Whether a listed file is assembly for the C compiler that was taken as
/// a source. Whether it is one is known once every file is seen.
fn is_cgo_assembly(listed: &Listed) -> bool {
    listed.list == List::S && Kind::of(&listed.name) == Some(Kind::CgoAssembly)
}

/// How a directory is read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reading {
    /// Which of Go's two readers to follow.
    pub flavour: Flavour,
    /// Whether the import comments of the package clauses are read too,
    /// as `go/build` reads them for the `go` command outside modules.
    pub comments: bool,
    /// Whether every file counts whatever its name and its build
    /// constraint say, as for files named on a command line: Go's
    /// `UseAllFiles`. A wrong `//go:build` line is an error all the
    /// same. Only `go/build` has it.
    pub all_files: bool,
}

/// What the directory `dir` holds as a package in the build `context`,
/// where `files` are its source files in the order Go meets them: the
/// order of their names for a directory.
pub fn import(context: &Context, reading: Reading, dir: &str, files: &[&Scanned]) -> Package {
    let mut importing = Importing {
        context,
        flavour: reading.flavour,
        reads_comments: reading.comments,
        takes_all: reading.all_files,
        package: Package {
            dir: dir.into(),
            name: "".into(),
            binary_only: false,
            import_comment: None,
            debug_lines: Vec::new(),
            fault: None,
            files: Vec::with_capacity(files.len()),
            declarations: Vec::new(),
        },
        first_file: "",
        first_comment_file: "",
        found: Vec::new(),
    };
    let gave_up = files.iter().try_for_each(|file| importing.file(file));
    if gave_up.is_break() {
        // The module index gives up at a wrong `//go:build` line. What
        // it listed so far stays, without the assembly for the C
        // compiler, which it lists last.
        let mut package = importing.package;
        package.files.retain(|listed| !is_cgo_assembly(listed));
        return package;
    }
    importing.finish()
}
