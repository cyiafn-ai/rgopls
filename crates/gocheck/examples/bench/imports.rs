//! The files of the case of imports and the importer of its one
//! package.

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

/// The importer of the one package `q`.
#[derive(Debug)]
pub struct Known(pub PkgId);

impl Importer for Known {
    fn import(&self, _: &mut Store, path: &str, _: &str) -> Result<PkgId, String> {
        if path == "q" {
            Ok(self.0)
        } else {
            Err(format!("no package {path}"))
        }
    }
}
