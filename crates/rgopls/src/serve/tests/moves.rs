//! The files of the folder `moves` of a recorded session, in which an
//! editor renames packages at their package clauses. The recorder
//! writes them to `folders/` from the texts it records with
//! (`record.sh renamedp`, from `dump/renamedp.go`), so the two cannot
//! differ.

use super::places::Furnished;

/// The files, each with its text: a library with a test inside it, one
/// outside it and a package below it, packages that import it, one
/// that imports the internal package too, a
/// package whose name is not its directory, a package with a file for
/// another system, a package that a replace line names, the root
/// package, and two directories with no Go file.
pub(super) const FILES: [Furnished; 19] = [
    ("moves/empty/deeper/", b""),
    ("moves/full/f.go", include_bytes!("folders/moves/full/f.go")),
    ("moves/go.mod", include_bytes!("folders/moves/go.mod")),
    (
        "moves/internal/deep/d.go",
        include_bytes!("folders/moves/internal/deep/d.go"),
    ),
    ("moves/keep/k.go", include_bytes!("folders/moves/keep/k.go")),
    ("moves/lib/l.go", include_bytes!("folders/moves/lib/l.go")),
    (
        "moves/lib/l_test.go",
        include_bytes!("folders/moves/lib/l_test.go"),
    ),
    (
        "moves/lib/notes.txt",
        include_bytes!("folders/moves/lib/notes.txt"),
    ),
    (
        "moves/lib/sub/s.go",
        include_bytes!("folders/moves/lib/sub/s.go"),
    ),
    (
        "moves/lib/x_test.go",
        include_bytes!("folders/moves/lib/x_test.go"),
    ),
    ("moves/lone/sub/", b""),
    ("moves/odd/o.go", include_bytes!("folders/moves/odd/o.go")),
    ("moves/root.go", include_bytes!("folders/moves/root.go")),
    ("moves/tags/t.go", include_bytes!("folders/moves/tags/t.go")),
    (
        "moves/tags/t_windows.go",
        include_bytes!("folders/moves/tags/t_windows.go"),
    ),
    ("moves/top/t.go", include_bytes!("folders/moves/top/t.go")),
    (
        "moves/use/more.go",
        include_bytes!("folders/moves/use/more.go"),
    ),
    ("moves/use/u.go", include_bytes!("folders/moves/use/u.go")),
    ("moves/vend/v.go", include_bytes!("folders/moves/vend/v.go")),
];
