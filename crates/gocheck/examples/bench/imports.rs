//! The files of the cases of imports and of package `unsafe`, and the
//! importer of the two.

use gocheck::Importer;
use gotypes::{PkgId, Store};

/// The start of the file of package `q` that another package uses:
/// the interface of its types.
pub const EXPORTS: &str = "package q\n\ntype I interface{ M() int }\n";

/// The group `at` of five declarations of package `q`: a constant, a
/// struct type, a method of it, a function and a variable.
pub fn exporting(at: usize) -> String {
    format!(
        "const C{at} = {at}\ntype T{at} struct{{ A, b int }}\nfunc (T{at}) M() int {{ return {at} }}\nfunc F{at}(x int) int {{ return x + C{at} }}\nvar V{at} T{at}\n"
    )
}

/// The start of the file that uses package `q`.
pub const IMPORTS: &str = "package p\n\nimport \"q\"\n\n";

/// The declaration `at` of a file that uses package `q`, of eight
/// kinds: a variable with a constant of `q` in its value, one of a
/// type of it, a literal of that type, a field and a method of the
/// two before, a function over its types, a call of a function of
/// it, a variable of its interface and a struct that embeds a type
/// of it.
pub fn importing(at: usize) -> String {
    let of = at / 8;
    let before = |back: usize| at - back;
    match at % 8 {
        0 => format!("var a{at} = q.C{of} + {at}\n"),
        1 => format!("var b{at} q.T{of}\n"),
        2 => format!("var c{at} = q.T{of}{{A: {at}}}\n"),
        3 => format!("var d{at} = c{}.A + b{}.M()\n", before(1), before(2)),
        4 => format!("func f{at}(x q.T{of}) q.I {{ return x }}\n"),
        5 => format!("var e{at} = q.F{of}(a{})\n", before(5)),
        6 => format!("var g{at} q.I = q.V{of}\n"),
        _ => format!("type S{at} struct {{\n\tq.T{of}\n\tn int\n}}\n"),
    }
}

/// The file of `count` declarations that use package `unsafe`.
pub fn sizes(count: usize) -> String {
    let text: String = (0..count).map(sized).collect();
    format!("package p\n\nimport \"unsafe\"\n\n{text}")
}

/// The declaration `at` of a file that uses package `unsafe`, of
/// eight kinds: a struct type, a variable of it, constants of its
/// size, of the alignment of a field and of the offset of another, a
/// pointer to the variable, a pointer that is moved and converted
/// back, a slice from the pointer to a field, and the pointer as a
/// number.
fn sized(at: usize) -> String {
    let before = |back: usize| at - back;
    match at % 8 {
        0 => format!(
            "type T{at} struct {{\n\ta int8\n\tb int64\n\tc [{}]int32\n}}\n",
            at % 7 + 1
        ),
        1 => format!("var v{at} T{}\n", before(1)),
        2 => format!(
            "const s{at} = unsafe.Sizeof(v{0}) + unsafe.Alignof(v{0}.b)\n",
            before(1)
        ),
        3 => format!(
            "const o{at} = unsafe.Offsetof(v{}.c) + s{}\n",
            before(2),
            before(1)
        ),
        4 => format!("var p{at} = unsafe.Pointer(&v{})\n", before(3)),
        5 => format!(
            "var q{at} = (*T{})(unsafe.Add(p{}, o{}))\n",
            before(5),
            before(1),
            before(2)
        ),
        6 => format!(
            "var l{at} = unsafe.Slice(&v{}.a, s{})\n",
            before(5),
            before(4)
        ),
        _ => format!(
            "var u{at} = uintptr(p{}) + unsafe.Sizeof(l{})\n",
            before(3),
            before(1)
        ),
    }
}

/// The importer of package `unsafe` and of the one package `q`, if
/// there is one.
#[derive(Debug)]
pub struct Known(pub Option<PkgId>);

impl Importer for Known {
    fn import(&self, store: &mut Store, path: &str, _: &str) -> Result<PkgId, String> {
        match (path, self.0) {
            ("unsafe", _) => Ok(store.universe.unsafe_pkg),
            ("q", Some(q)) => Ok(q),
            _ => Err(format!("no package {path}")),
        }
    }
}
