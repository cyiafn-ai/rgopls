//! The cases of generic types and of their instances of the benchmark.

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
