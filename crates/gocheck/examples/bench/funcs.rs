//! The cases of functions, calls and bodies of the benchmark.

/// The declaration `at` of a table of functions and methods, which is
/// one of eight kinds: a struct type, a method of it by value and one
/// by pointer, a function without a body, a variable of the struct,
/// and three variables whose values are a method value, a method
/// expression and the function.
pub fn declared(at: usize) -> String {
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
pub fn invoked(at: usize) -> String {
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
pub fn bodied(at: usize) -> String {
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
pub fn closure(at: usize) -> String {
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

/// The function `at` of a file of local types: it declares a struct
/// type that holds a pointer to itself, an alias of a slice of it, a
/// defined type of the function's parameter and an interface, and
/// makes values of each.
pub fn localized(at: usize) -> String {
    format!(
        "func D{at}(x int) int {{\n\ttype N struct {{\n\t\tnext *N\n\t\tv    int\n\t}}\n\ttype L = []N\n\ttype V int\n\ttype I interface{{ m() V }}\n\tvar i I\n\t_ = i\n\tl := L{{{{v: x}}, {{next: nil}}}}\n\tv := V(len(l))\n\treturn int(v) + l[0].v\n}}\n"
    )
}

/// The function `at` of a file of control flow: a loop with a
/// condition that continues or breaks, and a switch whose case falls
/// through to the default.
pub fn flowing(at: usize) -> String {
    format!(
        "func F{at}(x int, s []int) int {{\n\tn := 0\n\tfor i := 0; i < len(s); i++ {{\n\t\tif s[i] < 0 {{\n\t\t\tcontinue\n\t\t}} else if s[i] > x {{\n\t\t\tbreak\n\t\t}}\n\t\tn += s[i]\n\t}}\n\tswitch n % 3 {{\n\tcase 0:\n\t\treturn n\n\tcase 1, 2:\n\t\tn++\n\t\tfallthrough\n\tdefault:\n\t\treturn n * 2\n\t}}\n}}\n"
    )
}

/// The function `at` of a file of labels: two loops of which the inner
/// one continues or breaks the outer one by its label, and a `goto`
/// forward.
pub fn labelled(at: usize) -> String {
    format!(
        "func G{at}(s [][]int) int {{\n\tn := 0\nRows:\n\tfor i := 0; i < len(s); i++ {{\n\t\tfor j := 0; j < len(s[i]); j++ {{\n\t\t\tswitch {{\n\t\t\tcase s[i][j] < 0:\n\t\t\t\tcontinue Rows\n\t\t\tcase s[i][j] > 9:\n\t\t\t\tbreak Rows\n\t\t\t}}\n\t\t\tn += s[i][j]\n\t\t}}\n\t}}\n\tif n > 100 {{\n\t\tgoto Done\n\t}}\n\tn *= 2\nDone:\n\treturn n\n}}\n"
    )
}

/// The function `at` of a file of type switches and `select`: a type
/// switch with a name for the value and five clauses, and a `select`
/// that receives, sends and has a default.
pub fn switched(at: usize) -> String {
    format!(
        "func H{at}(x any, in chan int, out chan string) int {{\n\tn := 0\n\tswitch v := x.(type) {{\n\tcase int:\n\t\tn = v\n\tcase string, []byte:\n\t\tn = len(in)\n\t\t_ = v\n\tcase error:\n\t\tn = len(v.Error())\n\tcase nil:\n\t\treturn -1\n\tdefault:\n\t\tn = 1\n\t}}\n\tselect {{\n\tcase w := <-in:\n\t\tn += w\n\tcase w, ok := <-in:\n\t\tif ok {{\n\t\t\tn -= w\n\t\t}}\n\tcase out <- \"s\":\n\t\tn++\n\tdefault:\n\t}}\n\treturn n\n}}\n"
    )
}

/// The function `at` of a file of range statements: over a slice, a
/// map and the slices in it, a string, a channel, an integer and a
/// function, with variables declared, and one assigned.
pub fn ranged(at: usize) -> String {
    format!(
        "func R{at}(s []int, m map[string][]int, str string, in chan int, seq func(yield func(int, string) bool)) int {{\n\tn := 0\n\tfor i, v := range s {{\n\t\tn += i * v\n\t}}\n\tfor k, list := range m {{\n\t\tfor _, v := range list {{\n\t\t\tn += v + len(k)\n\t\t}}\n\t}}\n\tfor i, c := range str {{\n\t\tn += i + int(c)\n\t}}\n\tfor v := range in {{\n\t\tn -= v\n\t}}\n\tfor i := range 10 {{\n\t\tn += i\n\t}}\n\tfor i, name := range seq {{\n\t\tn += i + len(name)\n\t}}\n\tvar j int\n\tfor j = range s {{\n\t}}\n\treturn n + j\n}}\n"
    )
}
