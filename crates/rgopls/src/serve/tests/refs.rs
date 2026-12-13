//! The files of the folders `refs` and `far` of a recorded session,
//! in which an editor asks for references. The recorder writes them
//! to `folders/` from the texts it records with
//! (`record.sh seeds`, from `dump/referenced.go`), so the two cannot
//! differ.

use super::places::Furnished;

/// The files, each with its text: a library with a test inside it
/// and one outside it, a package between the library and the root
/// package, a package on top that imports only the one between, a
/// package with a type parameter, a type with a parameter and a
/// package that uses its instances, the root package of two files,
/// and beside the folder a package of another module.
pub(super) const FILES: [Furnished; 16] = [
    ("refs/go.mod", include_bytes!("folders/refs/go.mod")),
    ("refs/r.go", include_bytes!("folders/refs/r.go")),
    ("refs/s.go", include_bytes!("folders/refs/s.go")),
    ("refs/lib/l.go", include_bytes!("folders/refs/lib/l.go")),
    (
        "refs/lib/l_test.go",
        include_bytes!("folders/refs/lib/l_test.go"),
    ),
    (
        "refs/lib/x_test.go",
        include_bytes!("folders/refs/lib/x_test.go"),
    ),
    ("refs/mid/m.go", include_bytes!("folders/refs/mid/m.go")),
    ("refs/top/t.go", include_bytes!("folders/refs/top/t.go")),
    ("refs/gen/g.go", include_bytes!("folders/refs/gen/g.go")),
    ("refs/box/b.go", include_bytes!("folders/refs/box/b.go")),
    (
        "refs/box/use/u.go",
        include_bytes!("folders/refs/box/use/u.go"),
    ),
    ("refs/in/in.go", include_bytes!("folders/refs/in/in.go")),
    ("refs/f.txt", include_bytes!("folders/refs/f.txt")),
    (
        "refs/unsafe/unsafe.go",
        include_bytes!("folders/refs/unsafe/unsafe.go"),
    ),
    ("far/go.mod", include_bytes!("folders/far/go.mod")),
    ("far/o.go", include_bytes!("folders/far/o.go")),
];
