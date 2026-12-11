//! The benchmark: how long the checker takes for packages of constant,
//! variable and type declarations, and the memory its answer holds.
//!
//! `tools/gobench` is the same program for Go's `go/types`. Each line
//! is a case: its name, the median, the lowest and the highest time of
//! one check in nanoseconds, and the work, which is the errors plus
//! the names of the package and so says that both did the same.

use std::error::Error;
use std::hint::black_box;

use gocheck::{Checked, Config, Source, check};
use gosyntax::parser::{Mode, Parsed, parse_file};
use gotypes::{Store, names};
use stopwatch::{memory, report, weigh};

/// How many constants the large cases declare.
const COUNT: usize = 1000;

/// How many constants the case of `held/` declares.
const MANY: usize = 100_000;

/// A block of ten typed constants that count up.
fn small() -> String {
    let rows = ["A1", "A2", "A3", "A4", "A5", "A6", "A7", "A8", "A9"];
    format!(
        "package p\n\nconst (\n\tA0 uint8 = iota\n\t{}\n)\n",
        rows.join("\n\t")
    )
}

/// The declaration of the constant `at` of a table, which is one of
/// eight kinds and refers to the ones before it.
fn entry(name: &str, at: usize) -> String {
    let before = |back: usize| at - back;
    match at % 8 {
        0 => format!("const {name}{at} = {at}*3 + 1\n"),
        1 => format!("const {name}{at} int64 = {name}{}<<2 | 1\n", before(1)),
        2 => format!("const {name}{at} = \"s{at}\" + \"t\"\n"),
        3 => format!("const {name}{at} = float64({name}{}) / 3\n", before(3)),
        4 => format!("const {name}{at} = {name}{} == {at}\n", before(4)),
        5 => format!("const {name}{at} uint16 = {at} % 60000\n"),
        6 => format!("const {name}{at} = 2i * {at}\n"),
        _ => format!("const {name}{at} = ^{name}{}&0xff + 'a'\n", before(2)),
    }
}

/// A file of package `p` with the declarations `rows`.
fn file<R: Iterator<Item = String>>(rows: R) -> String {
    let rows: String = rows.collect();
    format!("package p\n\n{rows}")
}

/// A file of `count` constants of eight kinds, named with `name`.
fn table(name: &str, count: usize) -> String {
    file((0..count).map(|at| entry(name, at)))
}

/// The declaration of the variable `at` of a table, which is one of
/// eight kinds and refers to variables before it and after it.
fn variable(at: usize) -> String {
    let before = |back: usize| at - back;
    match at % 8 {
        0 => format!("var v{at} = {at}*3 + 1\n"),
        1 => format!("var v{at} int64 = int64(v{})<<2 | 1\n", before(1)),
        2 => format!("var v{at} = \"s{at}\" + \"t\"\n"),
        3 => format!("var v{at} = float64(v{}) / 3\n", before(3)),
        4 => format!("var v{at} = v{} == {at}\n", before(4)),
        5 => format!("var v{at} *int = &v{}\n", before(5)),
        6 => format!("var v{at} any = v{}\n", at + 1),
        _ => format!("var v{at}, w{at} = *v{} + 1, v{}\n", before(2), before(5)),
    }
}

/// The declaration `at` of a table of types, which is one of eight
/// kinds: six types that refer to types before them and after them,
/// a variable and a constant of such types.
fn typed(at: usize) -> String {
    let before = |back: usize| at - back;
    match at % 8 {
        0 => format!("type T{at} int\n"),
        1 => format!("type T{at} = []T{}\n", before(1)),
        2 => format!("type T{at} [4]*T{}\n", at + 1),
        3 => format!("type T{at} map[string]T{}\n", before(3)),
        4 => format!("type T{at} chan<- T{}\n", before(2)),
        5 => format!("type T{at} T{}\n", before(5)),
        6 => format!(
            "var x{at} T{} = T{}(T{}({at}))\n",
            before(1),
            before(1),
            before(6)
        ),
        _ => format!("const k{at} T{} = {at}\n", before(7)),
    }
}

/// The declaration `at` of a table of struct and function types,
/// which is one of eight kinds: three struct types and a function
/// type that refer to types before them, and four variables of such
/// types, two with a comparison or a conversion as their value.
fn shaped(at: usize) -> String {
    let before = |back: usize| at - back;
    match at % 8 {
        0 => format!("type S{at} struct {{ a int; b string `json:\"b\"`; c *S{at} }}\n"),
        1 => format!(
            "type S{at} struct {{ S{}; next *S{at}; x, y float64 }}\n",
            before(1)
        ),
        2 => format!("type F{at} func(a, b int, rest ...string) (n int, err error)\n"),
        3 => format!(
            "type S{at} struct {{ a [2]S{}; f F{}; _ int }}\n",
            before(3),
            before(1)
        ),
        4 => format!("var v{at} S{}\n", before(3)),
        5 => format!("var w{at} = v{} == v{}\n", before(1), before(1)),
        6 => format!(
            "var f{at} func(S{}, S{}) (S{}, error)\n",
            before(6),
            before(5),
            before(3)
        ),
        _ => format!(
            "var c{at} = (func(int, int, ...string) (int, error))(F{}(nil))\n",
            before(5)
        ),
    }
}

/// The declaration `at` of a table of interface types, which is one
/// of eight kinds: an interface of two methods, two that embed the
/// ones before, a constraint, and four variables of such types with
/// an assignment, a conversion and a comparison as their values.
fn faced(at: usize) -> String {
    let before = |back: usize| at - back;
    match at % 8 {
        0 => {
            format!("type I{at} interface {{ Read(p []byte) (n int, err error); Close() error }}\n")
        }
        1 => format!(
            "type J{at} interface {{ I{}; Write(p []byte) (n int, err error) }}\n",
            before(1)
        ),
        2 => format!(
            "type K{at} interface {{ I{}; J{}; String() string }}\n",
            before(2),
            before(1)
        ),
        3 => format!("type C{at} interface {{ ~int | ~string | ~float64; comparable }}\n"),
        4 => format!("var v{at} K{}\n", before(2)),
        5 => format!("var w{at} I{} = v{}\n", before(5), before(1)),
        6 => format!(
            "var x{at} = J{}(v{}) == w{}\n",
            before(5),
            before(2),
            before(1)
        ),
        _ => format!(
            "var y{at} interface {{ Close() error; Read(p []byte) (n int, err error) }} = w{}\n",
            before(2)
        ),
    }
}

/// The declaration `at` of a table of selectors, which is one of
/// eight kinds: two struct types, the second with the first embedded,
/// an interface, a struct with a pointer to the second and the
/// interface embedded, a variable of it, and three variables whose
/// values select fields at three depths, through pointers, and
/// methods of a value and of a type.
fn selected(at: usize) -> String {
    let before = |back: usize| at - back;
    match at % 8 {
        0 => format!("type S{at} struct {{ name string; count int; next *S{at} }}\n"),
        1 => format!("type T{at} struct {{ S{}; id int }}\n", before(1)),
        2 => format!("type I{at} interface {{ Name() string; Len() int }}\n"),
        3 => format!(
            "type U{at} struct {{ *T{}; I{}; tag string }}\n",
            before(2),
            before(1)
        ),
        4 => format!("var v{at} U{}\n", before(1)),
        5 => format!("var a{at} = v{0}.name + v{0}.tag\n", before(1)),
        6 => format!(
            "var b{at} = v{0}.next.next.count + v{0}.id + v{0}.T{1}.S{2}.count\n",
            before(2),
            before(5),
            before(6)
        ),
        _ => format!(
            "var c{at}, d{at} = v{}.Name, I{}.Len\n",
            before(3),
            before(5)
        ),
    }
}

/// The declaration `at` of a table of composite literals, which is
/// one of eight kinds: two struct types, the second with the first
/// embedded and a slice and a map, a struct literal by position, one
/// by keys with literals inside, a slice of structs and a map of
/// pointers whose elements leave their types out, an array that counts
/// its elements at indices, and a pointer to a slice of maps of
/// arrays.
fn composed(at: usize) -> String {
    let before = |back: usize| at - back;
    match at % 8 {
        0 => format!("type P{at} struct {{ x, y int; name string }}\n"),
        1 => format!(
            "type Q{at} struct {{ P{}; tags []string; by map[string]int }}\n",
            before(1)
        ),
        2 => format!("var a{at} = P{}{{1, 2, \"p\"}}\n", before(2)),
        3 => format!(
            "var b{at} = Q{}{{P{1}: P{1}{{x: {at}, name: \"q\"}}, tags: []string{{\"a\", \"b\", \"c\"}}, by: map[string]int{{\"a\": 1, \"b\": 2}}}}\n",
            before(2),
            before(3)
        ),
        4 => format!(
            "var c{at} = []P{}{{{{1, 2, \"a\"}}, {{x: 3}}, {{}}, {{name: \"d\", y: 4}}}}\n",
            before(4)
        ),
        5 => format!(
            "var d{at} = map[string]*Q{0}{{\"a\": {{}}, \"b\": {{tags: nil}}, \"c\": &Q{0}{{}}}}\n",
            before(4)
        ),
        6 => format!("var e{at} = [...]int{{0: 1, 5: 2, 3, 4, {at}%7 + 10: 9}}\n"),
        _ => format!(
            "var f{at} = &[]map[string][2]float64{{{{\"a\": {{1, 2}}}}, {{\"b\": {{3.5, 4}}, \"c\": {{}}}}}}\n"
        ),
    }
}

/// The declaration `at` of a table of index and slice expressions,
/// which is one of eight kinds: a struct type of a slice, a map of
/// arrays and a string, a variable of it, an element of the slice, an
/// element of an array in the map, an element of the map with the
/// value that says whether it is there, a slice of the string, an
/// element of a slice with three indices, and an element of a slice
/// of a constant string.
fn indexed(at: usize) -> String {
    let before = |back: usize| at - back;
    match at % 8 {
        0 => format!("type R{at} struct {{ xs []int; m map[string][4]byte; s string }}\n"),
        1 => format!("var r{at} R{}\n", before(1)),
        2 => format!("var a{at} = r{}.xs[3]\n", before(1)),
        3 => format!("var b{at} = r{}.m[\"k\"][2]\n", before(2)),
        4 => format!("var c{at}, ok{at} = r{}.m[\"a\"]\n", before(3)),
        5 => format!("var d{at} = r{}.s[1:3]\n", before(4)),
        6 => format!("var e{at} = r{}.xs[1:2:4][0]\n", before(5)),
        _ => format!("var f{at} = \"abcdef\"[2:][1]\n"),
    }
}

/// The declaration `at` of a table of type assertions, which is one
/// of eight kinds: an interface of two methods, a struct that embeds
/// it, a variable of the interface, an assertion to the struct, one
/// to a pointer to it with the value that says whether it holds, one
/// of `any` to the interface, a field of an assertion, and an
/// assertion that is impossible.
fn asserted(at: usize) -> String {
    let before = |back: usize| at - back;
    match at % 8 {
        0 => format!("type I{at} interface {{ m(); n() int }}\n"),
        1 => format!("type S{at} struct {{ I{}; x int }}\n", before(1)),
        2 => format!("var i{at} I{}\n", before(2)),
        3 => format!("var a{at} = i{}.(S{})\n", before(1), before(2)),
        4 => format!("var b{at}, ok{at} = i{}.(*S{})\n", before(2), before(3)),
        5 => format!("var c{at} = any(i{}).(I{})\n", before(3), before(5)),
        6 => format!("var d{at} = i{}.(S{}).x\n", before(4), before(5)),
        _ => format!("var e{at} = i{}.(struct{{ m int }})\n", before(5)),
    }
}

/// The declaration `at` of a table of calls of built-in functions,
/// which is one of eight kinds: a slice and a map that `make` makes,
/// the length and capacity of the slice, a constant of lengths, the
/// least of three values, a complex number, a pointer that `new` gives
/// with a copy of the slice, and the parts of the complex number.
fn called(at: usize) -> String {
    let before = |back: usize| at - back;
    match at % 8 {
        0 => format!("var s{at} = make([]int, {}, 10)\n", at % 7 + 1),
        1 => format!("var m{at} = make(map[string]int, {at})\n"),
        2 => format!("var n{at} = len(s{}) + cap(s{})\n", before(2), before(2)),
        3 => format!("const l{at} = len(\"abcdef\") + len([4]int{{}})\n"),
        4 => format!("var x{at} = min(n{}, len(m{}), 3)\n", before(2), before(3)),
        5 => format!("var c{at} = complex(float64(n{}), 1)\n", before(3)),
        6 => format!(
            "var p{at} = len(new([4]int)) + copy(s{}, s{})\n",
            before(6),
            before(6)
        ),
        _ => format!("var r{at} = real(c{}) + imag(c{})\n", before(2), before(2)),
    }
}

/// The declaration `at` of a table of functions and methods, which is
/// one of eight kinds: a struct type, a method of it by value and one
/// by pointer, a function without a body, a variable of the struct,
/// and three variables whose values are a method value, a method
/// expression and the function.
fn declared(at: usize) -> String {
    let before = |back: usize| at - back;
    match at % 8 {
        0 => format!("type T{at} struct{{ x int; s []string }}\n"),
        1 => format!("func (t T{}) M{at}(a int, b ...string) {{}}\n", before(1)),
        2 => format!("func (t *T{}) P{at}(m map[string]int) {{}}\n", before(2)),
        3 => format!("func F{at}(x, y int, t T{}) (int, error)\n", before(3)),
        4 => format!("var v{at} T{}\n", before(4)),
        5 => format!("var m{at} = v{}.M{}\n", before(1), before(4)),
        6 => format!("var e{at} = (*T{}).P{}\n", before(6), before(4)),
        _ => format!(
            "var f{at} func(int, int, T{}) (int, error) = F{}\n",
            before(7),
            before(4)
        ),
    }
}

/// The declaration `at` of a table of calls, which is one of eight
/// kinds: a variadic function of two results, a function of two
/// results, a struct type, a method of it, two pairs of variables
/// that share the results of a call, a variable that calls a method
/// with `append` in an argument, and a pair that calls the variadic
/// function with `...`.
fn invoked(at: usize) -> String {
    let before = |back: usize| at - back;
    match at % 8 {
        0 => format!("func F{at}(x int, s ...string) (int, error)\n"),
        1 => format!("func G{at}() (int, string)\n"),
        2 => format!("type T{at} struct{{ n int }}\n"),
        3 => format!("func (t T{}) M{at}(x int, y float64) int\n", before(1)),
        4 => format!("var a{at}, e{at} = F{}(1, \"a\", \"b\")\n", before(4)),
        5 => format!("var b{at}, c{at} = G{}()\n", before(4)),
        6 => format!(
            "var d{at} = T{}{{}}.M{}(len(append([]int{{}}, 1, 2)), 2.5)\n",
            before(4),
            before(3)
        ),
        _ => format!(
            "var g{at}, h{at} = F{}(b{}, []string{{\"x\"}}...)\n",
            before(7),
            before(2)
        ),
    }
}

/// The function `at` of a file of bodies: a body of straight-line
/// statements that declares, assigns, receives a map value with `,
/// ok`, calls the function before it and returns.
fn bodied(at: usize) -> String {
    let call = at.checked_sub(1).map_or_else(String::new, |before| {
        format!("\tk, e := B{before}(y, s)\n\t_, _ = k, e\n")
    });
    format!(
        "func B{at}(x int, s []string) (n int, err error) {{\n\ty := x + 1\n\tvar z = len(s)\n\ty += z\n\ty++\n\ta, b := y, s\n\t_ = b\n\tm := map[string]int{{}}\n\tv, ok := m[\"k\"]\n\t_ = ok\n{call}\tn = v + a\n\treturn n, nil\n}}\n"
    )
}

/// The declaration `at` of a file of function literals: a variable
/// whose value is a literal that calls the one before, or a function
/// whose body makes a literal that captures its variables and calls
/// it.
fn closure(at: usize) -> String {
    let before = at.saturating_sub(2);
    if at.is_multiple_of(2) {
        format!(
            "var L{at} = func(x int) int {{\n\ty := x + 1\n\treturn y\n}}\nvar M{at} = func() int {{ return L{before}(1) }}\n"
        )
    } else {
        format!(
            "func C{at}(s []int) (n int) {{\n\tadd := func(v int) {{ n += v }}\n\tadd(len(s))\n\tget := func() int {{ return n }}\n\treturn get()\n}}\n"
        )
    }
}

/// A file of `count` constants, each with an error of one of three
/// kinds.
fn wrong(count: usize) -> String {
    file((0..count).map(|at| match at % 3 {
        0 => format!("const e{at} int8 = {at} + 1000\n"),
        1 => format!("const e{at} = undefined{at}\n"),
        _ => format!("const e{at} = \"a\" + {at}\n"),
    }))
}

/// A file with one constant that joins `count` strings.
fn joined(count: usize) -> String {
    format!(
        "package p\n\nconst s = \"a\"{}\n",
        " + \"a\"".repeat(count - 1)
    )
}

/// A file of `count` constants, each of which refers to the next.
fn forward(count: usize) -> String {
    let rows = (0..count).map(|at| format!("const f{at} = f{} + 1\n", at + 1));
    file(rows.chain([format!("const f{count} = 0\n")]))
}

/// The store, what the checker found and the work: the errors plus
/// the names of the package.
type Answer = (Store, Checked, usize);

/// The files of a package after the parser.
struct Package {
    /// The texts.
    texts: Vec<String>,
    /// What the parser made of each.
    parsed: Vec<Parsed>,
}

impl Package {
    /// Parses `texts` as gopls parses a file.
    fn of(texts: Vec<String>) -> Self {
        let mode = Mode::ALL_ERRORS | Mode::PARSE_COMMENTS;
        let parsed = texts
            .iter()
            .map(|text| parse_file(text.as_bytes(), mode))
            .collect();
        Self { texts, parsed }
    }

    /// Checks the package in a new store.
    fn check(&self) -> Result<Answer, Box<dyn Error>> {
        let sources: Vec<Source<'_>> = self.texts.iter().zip(&self.parsed).map(source).collect();
        let mut store = Store::new();
        let checked = check(&mut store, &Config::default(), "p", &sources)?;
        let package = store.packages.get(checked.pkg).ok_or("no package")?;
        let work = checked.errors.len() + names(&store, package.scope).len();
        Ok((store, checked, work))
    }
}

/// A file as the checker takes it.
const fn source<'a>((text, parsed): (&'a String, &'a Parsed)) -> Source<'a> {
    Source {
        name: "p.go",
        src: text.as_bytes(),
        parsed,
    }
}

/// Times the check of the package of `texts` and prints the line of the
/// case `name`.
fn timed(name: &str, texts: Vec<String>) -> Result<(), Box<dyn Error>> {
    let package = Package::of(texts);
    package.check()?;
    report(name, || {
        black_box(&package)
            .check()
            .map_or(usize::MAX, |(.., work)| work)
    })?;
    Ok(())
}

/// Prints by how much the memory of the process grows while a package
/// of [`MANY`] constants is checked and its answer is held. Prints
/// nothing where the system does not report it.
fn held() -> Result<(), Box<dyn Error>> {
    let package = Package::of(vec![table("c", MANY)]);
    let before = memory("VmRSS:");
    let answer = package.check()?;
    let after = memory("VmRSS:");
    black_box(&answer);
    if let Some((before, after)) = before.zip(after) {
        weigh("held/table", after.saturating_sub(before), answer.2)?;
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    held()?;
    timed("check/small", vec![small()])?;
    timed("check/table", vec![table("c", COUNT)])?;
    timed("check/errors", vec![wrong(COUNT)])?;
    timed("check/joined", vec![joined(10 * COUNT)])?;
    timed("check/forward", vec![forward(2 * COUNT)])?;
    let files = (0..20).map(|file| table(&format!("c{file}x"), COUNT / 5));
    timed("check/files", files.collect())?;
    timed("check/vars", vec![file((0..COUNT).map(variable))])?;
    timed("check/types", vec![file((0..COUNT).map(typed))])?;
    timed("check/shapes", vec![file((0..COUNT).map(shaped))])?;
    timed("check/faces", vec![file((0..COUNT).map(faced))])?;
    timed("check/selects", vec![file((0..COUNT).map(selected))])?;
    timed("check/literals", vec![file((0..COUNT).map(composed))])?;
    timed("check/indexes", vec![file((0..COUNT).map(indexed))])?;
    timed("check/asserts", vec![file((0..COUNT).map(asserted))])?;
    timed("check/builtins", vec![file((0..COUNT).map(called))])?;
    timed("check/funcs", vec![file((0..COUNT).map(declared))])?;
    timed("check/calls", vec![file((0..COUNT).map(invoked))])?;
    timed("check/bodies", vec![file((0..COUNT).map(bodied))])?;
    timed("check/closures", vec![file((0..COUNT).map(closure))])
}
