//! What the `go` command reads the test files of a package for before
//! it writes the program that runs the tests: Go's `loadTestFuncs`. It
//! parses every test file whole, and refuses a test function that the
//! `testing` package could not call.

use gobuild::{Located, Place};
use gosyntax::ast::{Decl, Expr, FuncDecl, Tree};
use gosyntax::parser::{Mode, parse_file};
use gosyntax::scanner::{Error, adjusted, adjusted_error};
use gounicode::{decode_first, is_lower};

/// The name of the function that runs the tests of a package itself.
const TEST_MAIN: &[u8] = b"TestMain";

/// What is wrong with a test file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TestFault {
    /// It does not parse: the errors of the parser. Go shows the first
    /// by file name, line, column and message, and the file names are
    /// known to whoever knows the directory.
    Syntax(Vec<Located>),
    /// A function has the name of a test and not its signature: the
    /// place of the function and what Go says after it.
    Signature(Place, Box<str>),
    /// A second function is `TestMain`.
    TwoMains,
}

/// What the test files read so far say of the tests of a package.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TestFuncs {
    /// Whether a function is the `TestMain` that runs the tests.
    has_main: bool,
}

/// Whether the function `func` has one parameter whose type is a
/// pointer to a type named `arg`, and no result: Go's `isTestFunc`.
fn is_test_func(tree: &Tree, source: &[u8], func: FuncDecl, arg: &str) -> bool {
    let ty = tree.get(func.ty);
    let has_results = ty
        .results
        .is_some_and(|results| !tree.list(tree.get(results).list).is_empty());
    let [param] = tree.list(tree.get(ty.params).list) else {
        return false;
    };
    if has_results || tree.list(param.names).len() > 1 {
        return false;
    }
    let Expr::Star(star) = param.ty.kind() else {
        return false;
    };
    let pointee = tree.get(star).x.kind();
    let named = if let Expr::Ident(name) = pointee {
        name
    } else if let Expr::Selector(selector) = pointee {
        tree.get(selector).sel
    } else {
        return false;
    };
    tree.get(named).name(source) == arg.as_bytes()
}

/// Whether `name` is `prefix` and then no lower case letter: Go's
/// `isTest`. `Testify` is no test.
fn is_test(name: &[u8], prefix: &str) -> bool {
    name.strip_prefix(prefix.as_bytes())
        .is_some_and(|rest| decode_first(rest).is_none_or(|(next, _)| !is_lower(next)))
}

/// Go's `checkTestFunc`: what is wrong with the signature of the
/// function `func` named `name`, which the `testing` package calls with
/// a pointer to its type `arg`.
fn wrong_signature(tree: &Tree, source: &[u8], func: FuncDecl, arg: &str) -> Option<Box<str>> {
    let name = String::from_utf8_lossy(tree.get(func.name).name(source));
    let ty = tree.get(func.ty);
    let is_generic = ty
        .type_params
        .is_some_and(|params| !tree.list(tree.get(params).list).is_empty());
    let why = if is_generic {
        "test functions cannot have type parameters".into()
    } else if is_test_func(tree, source, func, arg) {
        return None;
    } else {
        let lower = arg.to_ascii_lowercase();
        format!("must be: func {name}({lower} *testing.{arg})")
    };
    Some(format!("wrong signature for {name}, {why}").into())
}

impl TestFuncs {
    /// Go's check of one function of a test file: the text of the
    /// fault, or nothing.
    fn check(
        &mut self,
        tree: &Tree,
        source: &[u8],
        func: FuncDecl,
    ) -> Result<(), Option<Box<str>>> {
        let name = tree.get(func.name).name(source);
        let arg = if name == TEST_MAIN {
            if is_test_func(tree, source, func, "T") {
                return Ok(());
            }
            "M"
        } else if is_test(name, "Test") {
            "T"
        } else if is_test(name, "Benchmark") {
            "B"
        } else if is_test(name, "Fuzz") {
            "F"
        } else {
            return Ok(());
        };
        if let Some(text) = wrong_signature(tree, source, func, arg) {
            return Err(Some(text));
        }
        if name == TEST_MAIN && std::mem::replace(&mut self.has_main, true) {
            return Err(None);
        }
        Ok(())
    }

    /// Reads the test file `source` as Go's `testFuncs.load` does, after
    /// the test files read before, and gives the first fault.
    ///
    /// # Errors
    ///
    /// What is wrong with the file.
    pub fn load(&mut self, source: &[u8]) -> Result<(), TestFault> {
        let parsed = parse_file(source, Mode::PARSE_COMMENTS);
        let (lines, directives) = (&parsed.lines, &parsed.directives);
        if !parsed.errors.is_empty() {
            let located = |error: &Error| Located {
                text: error.message.as_str().into(),
                place: Place::adjusted(source, adjusted_error(source, lines, directives, error)),
            };
            let errors = parsed.errors.iter().map(located).collect();
            return Err(TestFault::Syntax(errors));
        }
        let tree = &parsed.tree;
        for decl in tree.list(tree.file().decls) {
            let Decl::Func(id) = decl.kind() else {
                continue;
            };
            let func = tree.get(id);
            if func.recv.is_some() {
                continue;
            }
            match self.check(tree, source, func) {
                Ok(()) => {}
                Err(None) => return Err(TestFault::TwoMains),
                Err(Some(text)) => {
                    let offset = u32::try_from(tree.get(func.ty).func_pos.offset());
                    let at = adjusted(lines, directives, offset.unwrap_or(u32::MAX));
                    return Err(TestFault::Signature(Place::adjusted(source, at), text));
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{TestFault, TestFuncs};

    /// What Go says of the functions of one test file.
    fn fault(source: &str) -> Option<String> {
        match TestFuncs::default().load(source.as_bytes()) {
            Ok(()) => None,
            Err(TestFault::Syntax(errors)) => {
                let texts = errors.iter().map(|error| {
                    format!(
                        "{}:{}: {}",
                        error.place.line, error.place.column, error.text
                    )
                });
                Some(texts.collect::<Vec<_>>().join(", "))
            }
            Err(TestFault::Signature(at, text)) => {
                Some(format!("{}:{}: {text}", at.line, at.column))
            }
            Err(TestFault::TwoMains) => Some("two".into()),
        }
    }

    #[test]
    fn a_test_function_takes_one_pointer_to_its_type() {
        // Each row was given to `go list -test` as a test file: a
        // function, and the type that Go says its parameter must point
        // to, or nothing where Go takes the function.
        let rows = [
            ("func TestA(t *testing.T) {}", ""),
            ("func TestA(t *T) {}", ""),
            ("func TestA(*x.T) {}", ""),
            ("func Test(t *testing.T) {}", ""),
            ("func Testa(t int) {}", ""),
            ("func Test\u{c9}(t int) {}", "T"),
            ("func Test\u{e9}(t int) {}", ""),
            ("func (S) TestA(t int) {}", ""),
            ("func TestA(t testing.T) {}", "T"),
            ("func TestA(t *testing.B) {}", "T"),
            ("func TestA(t, u *testing.T) {}", "T"),
            ("func TestA(t *testing.T, u int) {}", "T"),
            ("func TestA() {}", "T"),
            ("func Test() {}", "T"),
            ("func TestA(t *testing.T) int", "T"),
            ("func TestA(t *testing.T) () {}", ""),
            ("func TestA(t *(testing.T)) {}", "T"),
            ("func TestA(t (*testing.T)) {}", "T"),
            ("func BenchmarkA(b *testing.T) {}", "B"),
            ("func BenchmarkA(b *testing.B) {}", ""),
            ("func FuzzA(f *testing.T) {}", "F"),
            ("func Fuzz_(f *testing.F) {}", ""),
        ];
        for (func, arg) in rows {
            let name = func.trim_start_matches("func ").split('(').next().unwrap();
            let lower = arg.to_lowercase();
            let wrong = format!(
                "3:1: wrong signature for {name}, must be: func {name}({lower} *testing.{arg})"
            );
            let expected = (!arg.is_empty()).then_some(wrong);
            assert_eq!(fault(&format!("package p\n\n{func}\n")), expected, "{func}");
        }
        assert_eq!(
            fault("package p\n\nfunc TestA[T any](t *testing.T) {}\n"),
            Some(
                "3:1: wrong signature for TestA, test functions cannot have type parameters".into()
            )
        );
    }

    #[test]
    fn main_is_a_test_or_runs_the_tests_once() {
        let file = |funcs: &str| fault(&format!("package p\n\n{funcs}\n"));
        let main = "func TestMain(m *testing.M) {}";
        assert_eq!(file(main), None);
        assert_eq!(file("func TestMain(t *testing.T) {}"), None, "a test");
        assert_eq!(
            file("func TestMain(t *testing.T) {}\nfunc TestMain(t *testing.T) {}"),
            None,
            "two tests"
        );
        assert_eq!(file(&format!("{main}\n{main}")), Some("two".into()));
        assert_eq!(
            file("func TestMain(a, b *M) {}"),
            Some("3:1: wrong signature for TestMain, must be: func TestMain(m *testing.M)".into())
        );
        assert_eq!(
            file("func TestMain[T any](t *testing.T) {}"),
            None,
            "Go does not look at the type parameters of a test of this name"
        );
        let mut funcs = TestFuncs::default();
        assert_eq!(
            funcs.load(format!("package p\n{main}\n").as_bytes()),
            Ok(())
        );
        assert_eq!(
            funcs.load(format!("package p_test\n{main}\n").as_bytes()),
            Err(TestFault::TwoMains),
            "one in each of two files"
        );
    }

    #[test]
    fn the_first_error_of_the_parser_is_the_fault() {
        assert_eq!(
            fault("package p\n\nfunc TestA(t *testing.T) {\n\nfunc {\n"),
            Some("5:6: expected '(', found '{'".into())
        );
        assert_eq!(
            fault("package p\n//line x.go:40\nfunc TestA() {}\n"),
            Some("40:0: wrong signature for TestA, must be: func TestA(t *testing.T)".into()),
            "a line directive moves the place"
        );
    }
}
