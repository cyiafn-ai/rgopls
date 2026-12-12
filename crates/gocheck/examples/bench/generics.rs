//! The case of generic types of the benchmark.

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
