//! The directories of a recorded session, and the files it finds
//! there: what `furnish` of the recorder makes.

use std::fs;
use std::path::{Path, PathBuf};

use super::{defs, moves, refs};

/// What a session calls the directory it has to itself.
pub(super) const PLACE: &str = "$DIR";

/// What it calls the directory above that one, which holds the
/// directory `bin` with the `go` command of a session that has one.
pub(super) const ABOVE: &str = "$HOME";

/// A file of the directory: its name and its text, which need not be
/// UTF-8.
pub(super) type Furnished = (&'static str, &'static [u8]);

/// The files of the directory, each with its text. A name that ends in
/// a slash is a directory.
const FILES: [Furnished; 49] = [
    ("b.txt", b"one\ntwo\n"),
    ("sub/", b""),
    ("mod/go.mod", b"module example.com/mod\n\ngo 1.27\n"),
    ("mod/a.go", b"package mod\n"),
    ("work/go.work", b"go 1.27\n\nuse ./m\n"),
    ("work/m/go.mod", b"module example.com/m\n\ngo 1.27\n"),
    ("work/m/m.go", b"package m\n"),
    ("bad/go.mod", b"module example.com/bad\n\nrequire (\n"),
    ("nomod/go.mod", b"go 1.27\n"),
    ("two/go.mod", b"module example.com/two\n"),
    ("two/in/go.mod", b"module example.com/two/in\n"),
    ("two/in/go.sum", b"example.com/x v1.0.0 h1:x\n"),
    ("wbad/go.work", b"use (\n"),
    ("wmiss/go.work", b"go 1.27\n\nuse (\n\t./gone\n\t./m\n)\n"),
    ("wmiss/m/go.mod", b"module example.com/wm\n"),
    ("wout/in/go.mod", b"module example.com/wout\n"),
    ("wout/in/a/a.go", b"package a\n"),
    ("wout/go.work", b"use ./in\n"),
    ("w2/go.work", b"use (\n\t./a\n\t./b\n)\n"),
    ("w2/a/go.mod", b"module example.com/w2a\n"),
    ("w2/b/go.mod", b"go 1.27\n"),
    ("src/g/g.go", b"package g\n"),
    ("dirmod/go.mod/", b""),
    ("wtwo/go.work", b"use (\n\t./one\n\t./two\n)\n"),
    ("wdir/go.work", b"use (\n\t./d\n\t./p\n)\n"),
    ("wdir/d/go.mod/", b""),
    ("wdir/p/go.mod", b"module example.com/p\n\nrequire (\n"),
    ("wfile/go.work", b"use ./f\n"),
    ("wfile/f", b"x\n"),
    ("wempty/go.work", b"go 1.27\n"),
    ("wout/other/go.mod", b"module example.com/other\n"),
    ("fold/go.mod", b"module example.com/fold\n\ngo 1.27\n"),
    ("fold/f.go", FOLDS.as_bytes()),
    ("fold/bad.go", b"package fold\n\nfunc H() {\n"),
    ("fold/f.txt", FOLDS.as_bytes()),
    ("fold/dir.go/", b""),
    // A go.mod with a byte that is not UTF-8 before what Go's printer
    // changes: Go's diff counts the byte as three.
    (
        "fold/testdata/go.mod",
        b"module   example.com/t // \xff\n\ngo   1.27\n",
    ),
    // A module whose packages the type checker is given: one with
    // errors, one imported by another, one whose files do not parse,
    // and a module inside it.
    ("typed/go.mod", b"module example.com/typed\n\ngo 1.27\n"),
    (
        "typed/a.go",
        b"package typed\n\nfunc F() int {\n\tvar x string = 1\n\treturn y\n}\n",
    ),
    (
        "typed/b.go",
        b"package typed\n\n// T is a type.\ntype T struct{ N int }\n\n// Helper helps.\nfunc Helper() int { return 1 }\n",
    ),
    (
        "typed/sub/s.go",
        b"package sub\n\n// Twice is n twice.\nfunc Twice(n int) int { return n + n }\n\n// Name is a name.\nvar Name = \"sub\"\n",
    ),
    (
        "typed/use/u.go",
        b"package use\n\nimport \"example.com/typed/sub\"\n\n// U uses sub.\nfunc U() string { return sub.Twice(sub.Name) }\n",
    ),
    (
        "typed/syn/x.go",
        b"package syn\n\nfunc F( {\n\tvar unused int\n}\n\nvar A int = \"a\"\n",
    ),
    (
        "typed/syn/y.go",
        b"package syn\n\nvar B int = \"b\"\n\nvar C = A + D\n",
    ),
    ("typed/in/go.mod", b"module far.example\n"),
    ("typed/in/in.go", b"package x\n\n// V is a value.\nconst V = 1\n"),
    (
        "typed/a_test.go",
        b"package typed\n\nfunc TestF() { var t int = F }\n",
    ),
    ("typed/unsafe/unsafe.go", b"package unsafe\n"),
    ("typed/testdata/t/t.go", b"package t\n\nvar X int = \"x\"\n"),
];

/// A Go file with a comment and brackets on several lines.
const FOLDS: &str =
    "package fold\n\n// F folds.\n// It does.\nfunc F() {\n\tprintln(\n\t\t1,\n\t)\n}\n";

/// The paths of the directories of a session.
pub(super) struct Places {
    pub(super) dir: String,
    pub(super) above: String,
}

impl Places {
    /// The names alone, for a session that touches no file.
    pub(super) fn nowhere() -> Self {
        let [dir, above] = [PLACE, ABOVE].map(str::to_owned);
        Self { dir, above }
    }

    /// `text` with the names of the directories instead of their
    /// paths.
    pub(super) fn named(&self, text: &str) -> String {
        text.replace(&self.dir, PLACE).replace(&self.above, ABOVE)
    }
}

/// Makes the directory that a session finds at `$DIR`, with the name
/// and the files the recorder gives it, in a new directory of its own,
/// and returns the path of that one and the paths as text.
pub(super) fn furnished() -> (PathBuf, Places) {
    let home = recorded::scratch("sessions").unwrap();
    let dir = home.join("ws");
    for (name, text) in FILES
        .into_iter()
        .chain(defs::FILES)
        .chain(refs::FILES)
        .chain(moves::FILES)
    {
        let path = dir.join(name);
        if name.ends_with('/') {
            fs::create_dir_all(path).unwrap();
            continue;
        }
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    let [dir, above] = [dir, home.clone()].map(|path| path.into_os_string().into_string().unwrap());
    (home, Places { dir, above })
}

/// Where the `go` command of a session writes down a command it ran,
/// as its script names the file.
const LOG: &str = r#""${0%/*}/../golog""#;

/// Writes the `go` command `script` of a session as the only program
/// of the directory `bin` of `home`, and returns that directory.
///
/// The script appends one line per command to a log. A shell writes a
/// long line in parts, and the commands of one load run at the same
/// time, so now and then two lines with an unsaved text in them came
/// out as one with the parts mixed. The script written here puts the
/// line in a file of the process first, which `cat` appends to the
/// log in one write; `cat` is named by its path, since the `PATH` of
/// a session holds the `go` command alone. A script that logs in
/// another way must be taught the same here.
pub(super) fn stand_in(home: &Path, script: &str) -> PathBuf {
    let bin = home.join("bin");
    fs::create_dir_all(&bin).unwrap();
    let own = LOG.replace("golog", "golog.$$");
    let whole = script.replace(
        &format!(">> {LOG}\n"),
        &format!("> {own}\n/bin/cat {own} >> {LOG}\n"),
    );
    assert_eq!(whole == script, !script.contains("golog"), "{script}");
    recorded::program(&bin.join("go"), &whole).unwrap();
    bin
}
