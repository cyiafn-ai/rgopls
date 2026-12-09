//! The directories of a recorded session, and the files it finds
//! there: what `furnish` of the recorder makes.

use std::fs;
use std::path::PathBuf;

/// What a session calls the directory it has to itself.
pub(super) const PLACE: &str = "$DIR";

/// What it calls the directory above that one, which holds the
/// directory `bin` with the `go` command of a session that has one.
pub(super) const ABOVE: &str = "$HOME";

/// The files of the directory, each with its text. A name that ends in
/// a slash is a directory.
const FILES: [(&str, &str); 36] = [
    ("b.txt", "one\ntwo\n"),
    ("sub/", ""),
    ("mod/go.mod", "module example.com/mod\n\ngo 1.27\n"),
    ("mod/a.go", "package mod\n"),
    ("work/go.work", "go 1.27\n\nuse ./m\n"),
    ("work/m/go.mod", "module example.com/m\n\ngo 1.27\n"),
    ("work/m/m.go", "package m\n"),
    ("bad/go.mod", "module example.com/bad\n\nrequire (\n"),
    ("nomod/go.mod", "go 1.27\n"),
    ("two/go.mod", "module example.com/two\n"),
    ("two/in/go.mod", "module example.com/two/in\n"),
    ("two/in/go.sum", "example.com/x v1.0.0 h1:x\n"),
    ("wbad/go.work", "use (\n"),
    ("wmiss/go.work", "go 1.27\n\nuse (\n\t./gone\n\t./m\n)\n"),
    ("wmiss/m/go.mod", "module example.com/wm\n"),
    ("wout/in/go.mod", "module example.com/wout\n"),
    ("wout/in/a/a.go", "package a\n"),
    ("wout/go.work", "use ./in\n"),
    ("w2/go.work", "use (\n\t./a\n\t./b\n)\n"),
    ("w2/a/go.mod", "module example.com/w2a\n"),
    ("w2/b/go.mod", "go 1.27\n"),
    ("src/g/g.go", "package g\n"),
    ("dirmod/go.mod/", ""),
    ("wtwo/go.work", "use (\n\t./one\n\t./two\n)\n"),
    ("wdir/go.work", "use (\n\t./d\n\t./p\n)\n"),
    ("wdir/d/go.mod/", ""),
    ("wdir/p/go.mod", "module example.com/p\n\nrequire (\n"),
    ("wfile/go.work", "use ./f\n"),
    ("wfile/f", "x\n"),
    ("wempty/go.work", "go 1.27\n"),
    ("wout/other/go.mod", "module example.com/other\n"),
    ("fold/go.mod", "module example.com/fold\n\ngo 1.27\n"),
    ("fold/f.go", FOLDS),
    ("fold/bad.go", "package fold\n\nfunc H() {\n"),
    ("fold/f.txt", FOLDS),
    ("fold/dir.go/", ""),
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
    for (name, text) in FILES {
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
