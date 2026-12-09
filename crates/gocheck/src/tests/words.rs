//! The words of the checker that no recorded answer shows: why a
//! package is not checked, and Go's names and numbers of the modes.

use crate::operand::Mode;
use crate::tests::deep::outcome;
use crate::{Unchecked, deep::DEEPEST};

#[test]
fn each_reason_not_to_check_says_what_it_is() {
    let said = [
        Unchecked::Syntax,
        Unchecked::BuiltinCall,
        Unchecked::Full,
        Unchecked::Deep,
    ]
    .map(|why| why.to_string());
    assert_eq!(
        said,
        [
            "the package has syntax that the checker does not check yet",
            "the package calls a built-in function",
            "the store of types is full",
            "the package is nested too deep",
        ]
    );
}

#[test]
fn the_reasons_are_the_ones_of_the_syntax_and_of_the_call() {
    let declined = |src: &str| outcome(src).err();
    assert_eq!(
        declined("package p\n\ntype a struct{}\n"),
        Some(Unchecked::Syntax)
    );
    assert_eq!(
        declined("package p\n\ntype a[P any] int\n"),
        Some(Unchecked::Syntax)
    );
    assert_eq!(
        declined("package p\n\nvar a [1]func()\n"),
        Some(Unchecked::Syntax)
    );
    assert_eq!(
        declined("package p\n\nconst a = []int{}\n"),
        Some(Unchecked::Syntax)
    );
    assert_eq!(
        declined("package p\n\nconst a = len(\"x\")\n"),
        Some(Unchecked::BuiltinCall)
    );
    assert_eq!(declined("package p\n\nconst a = 1\n"), None);
    assert_eq!(declined("package p\n\nvar a = 1\n"), None);
    assert_eq!(declined("package p\n\ntype a int\n"), None);
    assert_eq!(declined("package p\n\nvar a [1]map[int]chan int\n"), None);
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
