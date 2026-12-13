//! The cases of generic types, of their instances and of generic
//! functions of the benchmark.

/// The declaration `at` of a table of generic types, which is one of
/// eight kinds: a constraint interface of a union, a struct type of
/// one type parameter, a map type of two, a slice type whose
/// constraint is the interface, a function type, a struct type with a
/// union and an interface written in the list, a generic alias, and
/// an interface type that embeds the constraint. No declaration gives
/// a generic type its type arguments.
pub fn generic(at: usize) -> String {
    let before = |back: usize| at - back;
    match at % 8 {
        0 => format!("type C{at} interface{{ ~int | ~string | ~[]byte }}\n"),
        1 => format!("type L{at}[T any] struct{{ items []T; n int }}\n"),
        2 => format!("type M{at}[K comparable, V any] map[K]V\n"),
        3 => format!("type N{at}[T C{}] []T\n", before(3)),
        4 => format!("type F{at}[A, B any] func(A, ...B) (B, error)\n"),
        5 => format!(
            "type P{at}[T ~int | ~string, U interface{{ String() string }}] struct{{ t T; u *U; c chan T }}\n"
        ),
        6 => format!("type A{at}[T any] = map[string][]T\n"),
        _ => format!(
            "type I{at}[T any] interface{{ Get() T; Set(T); C{} }}\n",
            before(7)
        ),
    }
}

/// The declaration `at` of a table of instances, which is one of
/// eight kinds: a constraint interface, a generic struct type that
/// holds a pointer to its own instance, a generic map type, a generic
/// slice type with the constraint, a variable of an instance of the
/// struct, a variable whose value is a literal of an instance of the
/// map with an instance for its values, a struct type that embeds an
/// instance and has a field of another, and a variable whose value
/// selects through the embedded instance.
pub fn instance(at: usize) -> String {
    table(at, false)
}

/// The declaration `at` of a table of instances of generic aliases:
/// the table of [`instance`] with generic aliases of the struct, map
/// and slice types, where the struct holds no pointer to itself.
pub fn aliased(at: usize) -> String {
    table(at, true)
}

/// The declaration `at` of the table of instances of generic defined
/// types, or of generic aliases if `alias`.
fn table(at: usize, alias: bool) -> String {
    let before = |back: usize| at - back;
    let is = if alias { "= " } else { "" };
    let (next, through) = if alias {
        (String::new(), "")
    } else {
        (format!("next *L{at}[T]; "), ".next")
    };
    match at % 8 {
        0 => format!("type C{at} interface{{ ~int | ~string }}\n"),
        1 => format!("type L{at}[T any] {is}struct{{ items []T; {next}n int }}\n"),
        2 => format!("type M{at}[K comparable, V any] {is}map[K]V\n"),
        3 => format!("type N{at}[T C{}] {is}[]T\n", before(3)),
        4 => format!("var a{at} L{}[int]\n", before(3)),
        5 => format!(
            "var m{at} = M{}[string, L{}[int]]{{\"a\": a{}}}\n",
            before(3),
            before(4),
            before(1)
        ),
        6 => format!(
            "type S{at} struct{{ L{}[string]; ns N{}[int]; m M{}[int, *S{at}] }}\n",
            before(5),
            before(3),
            before(4)
        ),
        _ => format!(
            "var v{at} = len(S{}{{}}.items) + S{}{{}}{through}.n + a{}.n\n",
            before(1),
            before(1),
            before(3)
        ),
    }
}

/// The bodies of the eight kinds of generic functions of
/// [`parametrized`], each after the letter that its name starts with:
/// arithmetic and a conversion of a constant, a comparison in a
/// range over a slice, an index of a type parameter with a slice
/// under it, `make` and `append` over the keys of a map, an index and
/// a slice of a string or a slice of bytes, a method through a
/// pointer to a type parameter, a map under a type parameter that is
/// indexed and deleted from, and a conversion between type
/// parameters with `min`.
const GENERIC_FUNCS: [(&str, &str); 8] = [
    ("f", "[T ~int | ~float64](a, b T) T { return a*b + T(1) }"),
    (
        "g",
        "[T comparable](xs []T, x T) int { for i, v := range xs { if v == x { return i } }; return -1 }",
    ),
    (
        "h",
        "[S ~[]E, E any](s S) E { var zero E; if len(s) == 0 { return zero }; return s[len(s)-1] }",
    ),
    (
        "k",
        "[K comparable, V any](m map[K]V) []K { r := make([]K, 0, len(m)); for k := range m { r = append(r, k) }; return r }",
    ),
    (
        "c",
        "[T ~string | ~[]byte](s T) int { n := 0; for i := 0; i < len(s); i++ { if s[i] == ' ' { n++ } }; return n + len(s[1:]) }",
    ),
    (
        "p",
        "[T any, PT interface{ *T; Set(int) }](n int) T { var t T; PT(&t).Set(n); return t }",
    ),
    (
        "m",
        "[M ~map[K]V, K comparable, V ~int | ~int64](m M, k K) V { m[k]++; delete(m, k); return m[k] + V(len(m)) }",
    ),
    (
        "n",
        "[F ~float32 | ~float64, I ~int](f F, i I) F { return F(i) + f/2 + min(f, 1) }",
    ),
];

/// The declaration `at` of a table of generic functions, none of
/// which is called: one of the eight kinds of [`GENERIC_FUNCS`].
pub fn parametrized(at: usize) -> String {
    let kinds = GENERIC_FUNCS.get(at % 8);
    kinds.map_or_else(String::new, |(name, rest)| {
        format!("func {name}{at}{rest}\n")
    })
}

/// The declarations of a file of calls of generic functions, in groups
/// of eight, with `#` for the first number of the group: two generic
/// functions, a call that infers its type arguments, one that gives
/// them, a function value inferred from the type of its variable, a
/// generic function as an argument, a generic function that calls one
/// in its body, and a call with type arguments given in part.
pub const GENERIC_CALLS: [&str; 8] = [
    "func Map#[T, U any](s []T, f func(T) U) []U { r := make([]U, 0, len(s)); for _, x := range s { r = append(r, f(x)) }; return r }",
    "func Id#[T any](x T) T { return x }",
    "var a# = Map#([]int{1, 2}, func(i int) string { return \"\" })",
    "var b# = Map#[int, float64]([]int{3}, func(i int) float64 { return 0 })",
    "var c# func(string) string = Id#",
    "var d# = Map#([]string{\"x\"}, Id#)",
    "func s#[K comparable, V any](m map[K]V, k K) V { return Id#(m[k]) }",
    "var e# = s#(map[string]int{\"a\": 1}, \"a\") + len(Map#[int]([]int{}, Id#[int]))",
];

/// The declarations of a file of methods of generic types, in groups
/// of eight, as [`GENERIC_CALLS`]: a generic struct type, a method of a
/// value and one of a pointer receiver, a method that calls both, a
/// generic map type, a method with two receiver type parameters, a
/// variable that calls methods of instances, and a method value of an
/// instance.
pub const GENERIC_METHODS: [&str; 8] = [
    "type T#[P any] struct{ x P; n int }",
    "func (t T#[P]) Get() P { return t.x }",
    "func (t *T#[P]) Set(x P) { t.x = x; t.n++ }",
    "func (t *T#[Q]) Swap(x Q) Q { old := t.Get(); t.Set(x); return old }",
    "type M#[K comparable, V any] map[K]V",
    "func (m M#[K, V]) Keys() []K { r := make([]K, 0, len(m)); for k := range m { r = append(r, k) }; return r }",
    "var v# = len(M#[string, int]{}.Keys()) + (&T#[int]{}).Swap(1) + T#[int]{}.Get()",
    "var f# = (*T#[string]).Set",
];

/// The groups of eight declarations of `check/mtparams`: a generic
/// struct type, three methods with type parameters of their own, one
/// of them with a pointer receiver, a plain type with one generic
/// method, and calls that infer the methods' type arguments and that
/// give them.
pub const OWN_METHODS: [&str; 8] = [
    "type S#[T any] struct{ x T }",
    "func (s S#[T]) Map[U any](f func(T) U) U { return f(s.x) }",
    "func (s S#[T]) Pair[U, V any](u U, v V) (T, U, V) { return s.x, u, v }",
    "func (s *S#[T]) Fold[A any](a A, f func(A, T) A) A { return f(a, s.x) }",
    "type L# struct{}",
    "func (L#) Id[P comparable](p P) P { return p }",
    "var a# = len(S#[int]{}.Map(func(i int) string { return \"\" }) + L#{}.Id(\"x\"))",
    "var b# = (&S#[string]{}).Fold[int](0, func(a int, s string) int { return a + len(s) }) + L#{}.Id[int](1)",
];

/// The declaration `at` of a file of `kinds`, eight declarations to a
/// group that share its first number.
pub fn grouped(kinds: &[&str; 8], at: usize) -> String {
    let g = at - at % 8;
    let kind = kinds.get(at % 8).copied().unwrap_or_default();
    format!("{}\n", kind.replace('#', &g.to_string()))
}
