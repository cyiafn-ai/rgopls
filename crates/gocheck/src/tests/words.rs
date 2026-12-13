//! The words of the checker that no recorded answer shows: why a
//! package is not checked, and Go's names and numbers of the modes.

use crate::operand::Mode;
use crate::tests::deep::outcome;
use crate::{Unchecked, deep::DEEPEST};

#[test]
fn each_reason_not_to_check_says_what_it_is() {
    let said = [Unchecked::Syntax, Unchecked::Full, Unchecked::Deep].map(|why| why.to_string());
    assert_eq!(
        said,
        [
            "the package has syntax that the checker does not check yet",
            "the store of types is full",
            "the package is nested too deep",
        ]
    );
}

/// Why the package of the one file `body` after its package clause
/// is declined, if it is.
fn declined(body: &str) -> Option<Unchecked> {
    outcome(&format!("package p\n\n{body}\n")).err()
}

#[test]
fn the_reason_is_the_one_of_the_syntax() {
    let syntax = [
        "type a interface{ m0(); m1(); m2(); m3(); m4(); m5(); m6(); m7(); m8(); m9(); m10(); m11(); m0() }",
        "var a struct{ x int \"\\xff\" }",
        "import \"C\"",
        "import \"\\x43\"",
        "import `C`",
    ];
    for body in syntax {
        assert_eq!(declined(body), Some(Unchecked::Syntax), "{body}");
    }
}

#[test]
fn a_package_inside_the_slice_is_not_declined() {
    let checked = [
        "const a = 1",
        "var a = 1",
        "type a int",
        "type a[P any] int",
        "type a[P any] [P]int",
        "type a[P any] [len(P)]int",
        "type a[P any] struct{ f [1 + P]int }",
        "func f[P any]() {}",
        "func f[P ~int | ~string](x P) P { return x + x }",
        "func f[P any]() {}\nvar _ = f",
        "func f[P any]() {}\nfunc g() { f[int]() }",
        "var x f\nfunc f[P any]() {}",
        "type x struct{ y f }\nfunc f[P any]() {}",
        "type a[P any, Q interface{ ~[]P }] struct{ f [2]P; g map[string]Q }",
        "type a[P any] int\nvar b a",
        "type a[P any] int\nvar b a[int]",
        "type a[P any] struct{ next *a[P] }",
        "type a[P any] int\nvar b = a[int](0)",
        "type a[P any] = int\nvar b a[int]",
        "type a[P any] = int\nvar b a[int, int]",
        "type a[P any, Q a[int]] = int",
        "type a int\nvar b a[int]",
        "type a int\nfunc (a[P]) m() {}",
        "type a[P any] int\nfunc (a[P]) m() {}",
        "type a int\nfunc (a) m[P any]() {}",
        "type a[P any] int\nvar b = a[0]",
        "type a[P any] int\nvar b a[undefined]",
        "var a [1]map[int]chan int",
        "var f func(x int) struct{ y int }",
        "var a = append([]int{}, 1)",
        "var f func() int\nvar a = f()",
        "var a [1]func(x.y)",
        "var s struct{ f int }\nvar a = s.f",
        "var a = []int{}",
        "var a = func() {}",
        "var a = func() { for range 3 {} }",
        "var a struct{ x int \"\\u00e9\" }",
        "import \"q\"",
        "import \"unsafe\"",
        "import \"\\x75nsafe\"",
        "import . \"unsafe/q\"",
        "import \"c\"",
        "import unsafe \"q\"",
    ];
    for body in checked {
        assert_eq!(declined(body), None, "{body}");
    }
}

#[test]
fn a_mode_has_the_number_and_the_name_that_go_gives_it() {
    // The order and the names of `operandModeString` in Go's
    // `operand.go`.
    let modes = [
        (Mode::Invalid, "invalid operand"),
        (Mode::NoValue, "no value"),
        (Mode::Builtin, "built-in"),
        (Mode::TypeExpr, "type"),
        (Mode::Constant, "constant"),
        (Mode::Variable, "variable"),
        (Mode::MapIndex, "map index expression"),
        (Mode::Value, "value"),
        (Mode::NilValue, "nil"),
        (Mode::CommaOk, "comma, ok expression"),
        (Mode::CommaErr, "comma, error expression"),
        (Mode::CgoFunc, "cgo function"),
    ];
    for (number, (mode, name)) in modes.into_iter().enumerate() {
        assert_eq!(usize::from(mode.number()), number, "{name}");
        assert_eq!(mode.text(), name);
    }
}

#[test]
fn many_shallow_constants_are_not_deep() {
    // More expressions than the deepest chain has levels, none of
    // them deeper than three.
    let count = usize::try_from(DEEPEST).unwrap() / 2;
    let mut src = "package p\n\nconst a = 7\n".to_owned();
    for _ in 0..count {
        src.push_str("const _ = 1 + 1\n");
    }
    assert_eq!(outcome(&src), Ok((0, "7".to_owned())));
}
