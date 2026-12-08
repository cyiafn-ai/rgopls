package main

import "strings"

// seeds are texts that between them reach every production of the
// parser, and many of its errors.
var seeds = []string{
	"", "package", "package p", "package p\n", "package p;", "package _\n", "package 1\n", "package p.q\n", "// c\npackage p // d\n",
	"\ufeffpackage p\n", "package p\n\x00", "/* a */ package /* b */ p /* c */\n/* d */\n", "x\n", "@\n", "package p\n@\n",
	"package p\nimport \"a\"\n", "package p\nimport a \"a\"\nimport . \"b\"\nimport _ \"c\"\n", "package p\nimport (\n\t\"a\" // a\n\n\t// b\n\tb \"b\"\n)\n",
	"package p\nimport ()\n", "package p\nimport\n", "package p\nimport 1\n", "package p\nimport a\n", "package p\nimport `a`\n", "package p\nimport (\"a\"; \"b\")\n",
	"package p\nvar x int\nimport \"a\"\n", "package p\nimport \"a\", \"b\"\n", "package p\nimport ( \"a\"\n", "package p\nimport \"a\" \"b\"\n",
	"package p\nconst a = 1\n", "package p\nconst (\n\ta, b int = iota, 2 // c\n\td\n\te string\n)\n", "package p\nconst a\n", "package p\nconst a int\n", "package p\nconst\n",
	"package p\nvar a int\n", "package p\nvar a, b = 1, 2\n", "package p\nvar a int = 1\n", "package p\nvar (\n\ta int\n\t// d\n\tb = \"s\"\n)\n", "package p\nvar a\n", "package p\nvar a =\n", "package p\nvar a = b = c\n",
	"package p\nvar ()\n", "package p\nvar (a int; b int)\n", "package p\nvar a, = 1\n", "package p\nvar 1 = 1\n",
	"package p\ntype T int\n", "package p\ntype T = int\n", "package p\ntype (\n\tT int\n\tU = T // u\n)\n", "package p\ntype T\n", "package p\ntype T struct{}\n",
	"package p\ntype T struct {\n\ta, b int `tag` // c\n\tE\n\t*F\n\tp.G\n\t*p.H \"tag\"\n\t// d\n\tI[int]\n\tJ[int, string]\n\tk []int\n\tl [3]int\n\tm (int)\n}\n",
	"package p\ntype T struct { a int; b, c string; D; *E; (F); *(G); (*H) }\n", "package p\ntype T struct { a int b int }\n", "package p\ntype T struct { 1 }\n", "package p\ntype T struct { a }\n", "package p\ntype T struct {\n",
	"package p\ntype T struct { a [n]int; b []int; c [...]int; d [n]E; e p.E; f [n]p.E }\n", "package p\ntype T struct { a.b.c }\n", "package p\ntype T struct { A[B]; C[D, E]; f[n] int; g [n]int }\n",
	"package p\ntype T interface{}\n", "package p\ntype T interface {\n\tm()\n\tn(a int) (b string, err error) // c\n\tE\n\tp.F\n\t~int | string\n\t*G\n\tH[int]\n\tI | J\n\t(K)\n\tint\n\t[]int | map[string]int\n\tm2[T any]()\n}\n",
	"package p\ntype T interface { m(); n() int; E; ~int }\n", "package p\ntype T interface { m( }\n", "package p\ntype T interface { ~ }\n", "package p\ntype T interface { a | }\n", "package p\ntype T interface { 1 }\n",
	"package p\ntype T interface { m[P any](x P); E[int]; F[int] | G }\n", "package p\ntype T interface { m[] }\n", "package p\ntype T interface { m[P any] }\n",
	"package p\ntype T func(a, b int, c ...string) (d int, e error)\n", "package p\ntype T func()\n", "package p\ntype T func(int, string) int\n", "package p\ntype T func(a int, string)\n", "package p\ntype T func(a, b)\n",
	"package p\ntype T func(...int, string)\n", "package p\ntype T func(a ...int, b string)\n", "package p\ntype T func() (...int)\n", "package p\ntype T func(a b c)\n", "package p\ntype T func(a.b, c)\n", "package p\ntype T func(, a int)\n",
	"package p\ntype T func(a int,)\n", "package p\ntype T func(a int\n)\n", "package p\ntype T func(a int b int)\n", "package p\ntype T func([]int, *T, chan int, map[a]b, func(), struct{}, interface{}, (T))\n", "package p\ntype T func(a, b []int, c, d *T)\n",
	"package p\ntype T map[string][]int\n", "package p\ntype T map[string]\n", "package p\ntype T map string int\n", "package p\ntype T chan int\n", "package p\ntype T chan<- int\n", "package p\ntype T <-chan int\n", "package p\ntype T chan<- <-chan int\n",
	"package p\ntype T <-chan <-chan int\n", "package p\ntype T chan <-chan chan<- int\n", "package p\ntype T <-int\n", "package p\ntype T chan\n", "package p\ntype T *int\n", "package p\ntype T **p.Q\n", "package p\ntype T (int)\n", "package p\ntype T ((p.Q))\n",
	"package p\ntype T []int\n", "package p\ntype T [3]int\n", "package p\ntype T [...]int\n", "package p\ntype T [n]int\n", "package p\ntype T [a.b]int\n", "package p\ntype T [n*2]int\n", "package p\ntype T [n]\n", "package p\ntype T [\n",
	"package p\ntype T[P any] struct{}\n", "package p\ntype T[P any, Q comparable] []P\n", "package p\ntype T[P, Q any] map[P]Q\n", "package p\ntype T[P *Q] int\n", "package p\ntype T[P *Q,] int\n", "package p\ntype T[P (Q)] int\n", "package p\ntype T[P (Q),] int\n",
	"package p\ntype T[P *[]int] int\n", "package p\ntype T[P ([]int)] int\n", "package p\ntype T[P *Q|R] int\n", "package p\ntype T[P *Q|~R] int\n", "package p\ntype T[P *Q|R|~S, U any] int\n", "package p\ntype T[P ~int|string] int\n", "package p\ntype T[P interface{ ~int }] int\n",
	"package p\ntype T[P []E] int\n", "package p\ntype T[P [n]E] int\n", "package p\ntype T[P] int\n", "package p\ntype T[P Q] int\n", "package p\ntype T[P.Q] int\n", "package p\ntype T[P+1] int\n", "package p\ntype T[P*2] int\n", "package p\ntype T[P(2)] int\n", "package p\ntype T[P(a, b)] int\n", "package p\ntype T[P(a...)] int\n",
	"package p\ntype T[] int\n", "package p\ntype T[P any] = U[P]\n", "package p\ntype T[P any,] int\n", "package p\ntype T[P any, ] int\n", "package p\ntype T[P *struct{}] int\n", "package p\ntype T[P *Q|func()|R] int\n", "package p\ntype T[P (*Q)|R] int\n", "package p\ntype T[a|b|c] int\n", "package p\ntype T[a|b|~c] int\n", "package p\ntype T[a b|c] int\n", "package p\ntype T[P any\n",
	"package p\nfunc f()\n", "package p\nfunc f() {}\n", "package p\nfunc f(a int) int { return a }\n", "package p\nfunc (r T) m() {}\n", "package p\nfunc (r *T[P]) m(a, b P) (c P, err error) {}\n", "package p\nfunc f[P any](a P) {}\n", "package p\nfunc f[P any, Q ~int|string](a P, b ...Q) {}\n",
	"package p\nfunc f[]() {}\n", "package p\nfunc f\n", "package p\nfunc f(\n", "package p\nfunc () {}\n", "package p\nfunc f()\n{\n}\n", "package p\nfunc f() int\n", "package p\nfunc f() (int, string) {}\n", "package p\nfunc (T) (U) m() {}\n", "package p\nfunc f() {\n", "package p\nfunc f() { } }\n",
	"package p\nfunc (r T) m[P any]() {}\n", "package p\nfunc f(a int, b) {}\n", "package p\nfunc f(a, b int, c) {}\n", "package p\nfunc f() ; {}\n", "package p\nfunc f() {} func g() {}\n", "package p\n// doc\nfunc f() {} // line\n",
	"package p\nfunc f() { a := 1; b, c := 2, 3; a = b; a, b = b, a; a += 1; a -= 1; a *= 2; a /= 2; a %= 2; a &= 1; a |= 1; a ^= 1; a <<= 1; a >>= 1; a &^= 1; a++; b-- }\n",
	"package p\nfunc f() { x := a + b - c*d/e%f&g|h^i<<j>>k&^l; y := a == b && c != d || e < f || g <= h || i > j || k >= l; z := !a; w := -a + +b ^ ^c; v := &a; u := *v; t := <-c }\n",
	"package p\nfunc f() { _ = a.b.c; _ = a[i]; _ = a[i:j]; _ = a[:]; _ = a[i:]; _ = a[:j]; _ = a[i:j:k]; _ = a[:j:k]; _ = a.(T); _ = f(a, b...); _ = f(); _ = f(a,); _ = T{1, 2}; _ = T{a: 1, b: 2,}; _ = []int{}; _ = [...]int{1}; _ = map[string]int{\"a\": 1}; _ = struct{ a int }{1}; _ = [][]int{{1}, {2, 3}}; _ = &T{}; _ = p.T{}; _ = G[int]{}; _ = G[int, string]{}; _ = f[int](1) }\n",
	"package p\nfunc f() { _ = a[]; _ = a[i:j:]; _ = a[::k]; _ = a[i::k]; _ = a[1 2]; _ = a.; _ = a.(; _ = a.(type); _ = f(a b); _ = f(a...,); _ = f(a..., b); _ = T{a b}; _ = T{a: b: c} }\n",
	"package p\nfunc f() { _ = 1 + ; _ = * ; _ = (a; _ = (a)); _ = a +* b; _ = <-chan int(nil); _ = <-(chan int)(nil); _ = (<-chan int)(nil); _ = <-chan <-chan int(nil); _ = <-a <- b }\n",
	"package p\nfunc f() { _ = func() {}; _ = func(a int) int { return a }(1); go func() {}(); defer func() {}(); _ = func() }\n", "package p\nfunc f() { _ = 1; _ = 1.5; _ = 1i; _ = 'a'; _ = \"s\"; _ = `r`; _ = 0x1p-2; _ = 0b101; _ = 0o17; _ = 1_000; _ = \"\\n\\\"\"; _ = '\\'' }\n",
	"package p\nfunc f() { _ = 08; _ = 1e; _ = 0x; _ = 'ab'; _ = \"abc; _ = `abc }\n", "package p\nfunc f() { _ = \"a\nb\" }\n", "package p\nfunc f() { _ = `a\r\nb` }\n", "package p\nfunc f() { /* a\r\nb */ }\n", "package p\nfunc f() { // a\r\n}\r\n",
	"package p\nfunc f() { if a {} }\n", "package p\nfunc f() { if a := b; a {} else if c {} else {} }\n", "package p\nfunc f() { if ; a {} }\n", "package p\nfunc f() { if {} }\n", "package p\nfunc f() { if a; {} }\n", "package p\nfunc f() { if a\n{} }\n", "package p\nfunc f() { if a {} else }\n", "package p\nfunc f() { if a {} else b }\n",
	"package p\nfunc f() { if a = b {} }\n", "package p\nfunc f() { if a := b {} }\n", "package p\nfunc f() { if var a = b; a {} }\n", "package p\nfunc f() { if a; b; c {} }\n", "package p\nfunc f() { if T{} == x {} }\n", "package p\nfunc f() { if (T{}) == x {} }\n", "package p\nfunc f() { if x == (T{a: 1}) {} }\n", "package p\nfunc f() { if a, b {} }\n", "package p\nfunc f() { if a++ {} }\n",
	"package p\nfunc f() { for {} }\n", "package p\nfunc f() { for a {} }\n", "package p\nfunc f() { for i := 0; i < n; i++ {} }\n", "package p\nfunc f() { for ; ; {} }\n", "package p\nfunc f() { for ; a; {} }\n", "package p\nfunc f() { for i := 0; ; {} }\n", "package p\nfunc f() { for ; ; i++ {} }\n", "package p\nfunc f() { for a; b {} }\n",
	"package p\nfunc f() { for range x {} }\n", "package p\nfunc f() { for i := range x {} }\n", "package p\nfunc f() { for i, v := range x {} }\n", "package p\nfunc f() { for i, v = range x {} }\n", "package p\nfunc f() { for i = range x {} }\n", "package p\nfunc f() { for a, b, c := range x {} }\n", "package p\nfunc f() { for i += range x {} }\n", "package p\nfunc f() { for range 10 {} }\n",
	"package p\nfunc f() { for i := range x; i < n; {} }\n", "package p\nfunc f() { for a = b {} }\n", "package p\nfunc f() { for a := b {} }\n", "package p\nfunc f() { for {\n", "package p\nfunc f() { for }\n", "package p\nfunc f() { for range {} }\n", "package p\nfunc f() { for i := range T{} {} }\n",
	"package p\nfunc f() { switch {} }\n", "package p\nfunc f() { switch a { case 1, 2: b(); fallthrough; case 3: default: c() } }\n", "package p\nfunc f() { switch a := b; a { default: } }\n", "package p\nfunc f() { switch a := b; { } }\n", "package p\nfunc f() { switch ; a { } }\n", "package p\nfunc f() { switch ; { } }\n",
	"package p\nfunc f() { switch x.(type) { case int, string: case nil: default: } }\n", "package p\nfunc f() { switch v := x.(type) { case T: _ = v } }\n", "package p\nfunc f() { switch v = x.(type) { } }\n", "package p\nfunc f() { switch a := 1; v := x.(type) { } }\n", "package p\nfunc f() { switch a, b := x.(type) { } }\n", "package p\nfunc f() { switch a = b { } }\n",
	"package p\nfunc f() { switch a { case: } }\n", "package p\nfunc f() { switch a { case 1 } }\n", "package p\nfunc f() { switch a { b() } }\n", "package p\nfunc f() { switch a { default } }\n", "package p\nfunc f() { switch a {\n", "package p\nfunc f() { switch x.(type); y { } }\n", "package p\nfunc f() { switch (x.(type)) { } }\n",
	"package p\nfunc f() { select {} }\n", "package p\nfunc f() { select { case a := <-c: case b, ok := <-c: case c <- 1: case <-d: case e = <-c: default: } }\n", "package p\nfunc f() { select { case a, b, c := <-d: case a, b <- c: case a, b: case : } }\n", "package p\nfunc f() { select { case a } }\n", "package p\nfunc f() { select { a } }\n",
	"package p\nfunc f() { go g(); defer h(); go (g()); defer (h()); go g; defer 1; go func() {}; go; defer }\n", "package p\nfunc f() { return; return 1; return 1, 2; return\n}\n", "package p\nfunc f() { break; continue; goto L; break L; continue L; fallthrough; goto; L: ; M: for {}; 1: ; a, b: ; N: }\n",
	"package p\nfunc f() { c <- 1; c <- <-d; a, b <- 1; <-c; x; x, y; ; ; {}; { {} }; var a int; const b = 1; type T int; type (U int) }\n", "package p\nfunc f() { import \"a\"; func g() {}; else; case 1: }\n", "package p\nfunc f() { a := ; := b; a = ; = b; a + = b }\n",
	"package p\nfunc f() { a.b.c() ; a.b[c](d)[e:f].g.(h).i }\n", "package p\nfunc f() { _ = ((((a)))) ; _ = -!^+*&<-a ; _ = a.(b).(c) ; _ = f()()() ; _ = a[b][c][d] ; _ = T{{{}}} }\n", "package p\nfunc f() { _ = a || b && c == d + e * f ; _ = a * b + c == d && e || f }\n",
	"package p\nfunc f() { _ = []struct{ a int }{{1}, {a: 2}} ; _ = map[T]U{{}: {}, T{}: U{}} ; _ = [2][]T{0: {}, 1: {{}}} ; _ = (T){} ; _ = (*T){} ; _ = (p.T){} }\n", "package p\nfunc f() { _ = func() T { return T{} }() ; _ = interface{}(nil) ; _ = chan int(nil) ; _ = []int(nil) ; _ = map[a]b(nil) ; _ = struct{}{} ; _ = *T(nil) ; _ = (*T)(nil) }\n",
	"package p\nfunc f() { _ = f[int] ; _ = f[int, string] ; _ = f[[]int] ; _ = f[map[a]b, chan c] ; _ = f[int,] ; _ = f[func()] ; _ = f[*T] ; _ = f[a.b] ; _ = f[struct{}] ; _ = a[b:c, d] }\n",
	"package p\n//line a.go:10\nvar 1\n//line b.go:5:3\nvar 2\n/*line :7:1*/var 3\n", "package p\n//line a.go:1\nfunc f() { ) ) }\n//line a.go:1\nfunc g() { ) }\n", "//line z.go:1\npackage p\nvar 1\n//line a.go:1\nvar 2\n",
	"package p\n// a\n\n// b\n// c\nvar x int // d\n// e\n\nvar (\n\t// f\n\ty int // g\n\t// h\n)\n// i", "package p\nvar x int /* a */ /* b */\n/* c */ var y int\n", "package p\nfunc f() { a /* 1 */ = /* 2 */ b // 3\n\t// 4\n} // 5\n", "package p\ntype T struct {\n\t// a\n\tx int // b\n\n\t// c\n\n\ty int /* d */ // e\n}\n",
	"package p\nfunc f() { a := []int{1, 2,\n3}\nb(1,\n2)\nc := []int{1, 2\n}\nd(1, 2\n)\n}\n", "package p\nfunc f() (a int, b string,) {}\nfunc g(a int\n) {}\n", "package p\nfunc f() { x := T{a: 1 b: 2}; y := []int{1 2} }\n",
	"package p\nvar a = b.\nvar c = d.\n}\n", "package p\nfunc f() { a.\n}\nfunc g() {}\n", "package p\nfunc f() { a.(\n}\n", "package p\nfunc f() { if a.\n{}\n}\n", "package p\nfunc f() {{{{{{{{{{{{}}}}}}}}}}}}\n", "package p\n) ) ) ) ) ) ) ) ) ) ) ) ) )\n", "package p\nvar a = 1 var b = 2 var c = 3 var d = 4\n",
	"package p\n1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n13\n", "package p\nfunc f() {\n1 2\n3 4\n5 6\n7 8\n9 10\n11 12\n13 14\n15 16\n17 18\n19 20\n21 22\n23 24\n}\n", "package p\nvar _ = \"a\n\"b\n\"c\n\"d\n\"e\n\"f\n\"g\n\"h\n\"i\n\"j\n\"k\n\"l\n\"m\n",
	"a", "a + b", "a +", "(a)", "a b", "a\n", "a;", "a;b", "[]int", "map[a]b", "func()", "func() {}", "struct{ a int }", "interface{ m() }", "chan int", "*a", "a.b", "a[b]", "a(b)", "T{}", "a = b", "a == b", "<-a", "a <- b", "1", "\"s\"", "'c'", "-1", "a.(type)", "a[b:c]", "f[int]", "x /* c */", "// c\nx", "x // c", "",
	"a +\n b", "(", ")", "{", "}", "a, b", "a...", "...a", "~a", "a | b", "*[]int", "[...]int{1}", "func(a int) { return }", "a.(T)", "@", "1 2", "a := b",
	// Each text from here on catches a deliberate break of the Rust
	// parser that the texts above let pass.
	"package p\ntype T[P any, Q ...int] int\n", "package p\nfunc f[P ...int]() {}\n", "package p\ntype T[a || b]int\n", "package p\ntype T[a = b]int\n",
	"package p\nfunc f() { if x := func() { type T [N]int }; x == T{} {} }\n", "package p\nfunc f() { if x := func() {}; x == T{} {} }\n", "package p\nfunc f() { if g(x) == T{} {} }\n",
	"package p\nvar _ = f(a... b\n)\n", "package p\nvar _ = <-<-chan int\n", "package p\nvar _ = <-chan<- int\n",
	"package p\nfunc f() { for L: ; ; {} }\n", "package p\nfunc f() { for ; L: ; {} }\n", "package p\nfunc f() { for ; ; L: {} }\n",
	"package p\nfunc f() { if L: ; x {} }\n", "package p\nfunc f() { if x; L: {} }\n",
	"package p\nfunc f() { switch L: ; x {} }\n", "package p\nfunc f() { switch x; L: {} }\n", "package p\nfunc f() { switch L: {} }\n",
	"package p\nfunc f(a int, []string) {}\n", "package p\ntype T[P, Q] int\n", "package p\ntype T[P any, []int] int\n", "package p\ntype T[[]int] int\n", "package p\nfunc f[[]int]() {}\n", "package p\nfunc f[P any, []int]() {}\n",
	"package p\nfunc f[P any, *Q|R]() {}\n", "package p\nfunc f[...T|U]() {}\n", "package p\nfunc f[P ...T|U]() {}\n", "package p\nfunc f[P ~T|U, ~V|W]() {}\n", "package p\nfunc f(a ...int, b ...int, c int) {}\n",
	"package p\n" + strings.Repeat("var 1\n", 11), "package p\n" + strings.Repeat("var 1\n", 12),
	"package p\nfunc f() { return a = b }\n", "package p\nfunc f() { switch { case a = b: } }\n",
	"package p\nfunc f() { if _ = interface{ E[T{}] }(nil); x {} }\n", "package p\nfunc f() { if _ = interface{ E[A, T{}] }(nil); x {} }\n",
	"package p\nfunc f() { if _ = interface{ E[A] }(nil); x == T{} {} }\n", "package p\nfunc f() { if _ = interface{ E[A, B] }(nil); x == T{} {} }\n",
	"package p\ntype T interface { m[P ...int]() }\n", "package p\nvar x [n,]int\n", "package p\ntype T struct { a [n,]int }\n",
	"package p\nfunc f() { if _ = [T{}.n]int{}; x {} }\n", "package p\nfunc f() { if _ = [n]int{}; x == T{} {} }\n",
	"package p\nfunc f() { if _ = func(a [T{}.n]int) {}; x {} }\n", "package p\nfunc f() { if _ = func(a [n]int) {}; x == T{} {} }\n",
	"package p\ntype T struct { *(*E) }\n", "package p\nimport ( {} \"a\" )\n", "package p\nimport (\n\t\"a\"}\n)\n", "package p; var _ = &]if{1}", "package p\nvar _ = continue\n",
	"package p\nvar _ = 08\nvar 1; var 2\n", "package p\nvar _ = 08\nfunc f() { a b; c d }\n", "_ /* c\n * `", "package p\nfunc f() { if _ = interface{ E[A, B] }(nil); (T{}) == x {} }\n",
	"package p\ntype T func[P any]()\n", "package p\nvar x []T[A B]\n", "package p\nfunc f() { if _ = []T[A]{}; y == U{} {} }\n", "package p\nvar x []T[]\n",
}

// plain holds what an edit mostly puts in: every keyword and operator,
// and a few operands.
var plain = []string{
	"break", "case", "chan", "const", "continue", "default", "defer", "else", "fallthrough", "for", "func", "go", "goto", "if", "import", "interface", "map", "package", "range", "return", "select", "struct", "switch", "type", "var",
	"+", "-", "*", "/", "%", "&", "|", "^", "<<", ">>", "&^", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "<<=", ">>=", "&^=", "&&", "||", "<-", "++", "--", "==", "<", ">", "=", "!", "~", "!=", "<=", ">=", ":=", "...", "(", "[", "{", ",", ".", ")", "]", "}", ";", ":",
	"x", "y", "T", "_", "int", "nil", "1", "2.5", "'c'", "\"s\"", "`r`", "\n", "\n\n", " ", "\t", "// c\n", "/* c */", "/* c\n */", "x.y", "f()", "[]int", "T{}", "(x)", "*T", "func()", "{}", "()", "[]", "{\n}", "x, y", "x := 1", "x = 1", "x int",
}

// odd holds what an edit sometimes puts in: text that is rarely right
// where it lands.
var odd = []string{
	"\"", "`", "'", "\\", "/*", "*/", "//", "\r", "\r\n", "\x00", "\xff", "\ufeff", "\u00a0", "é", "世", "@", "#", "$", "?", "0x", "1e", "08", "'ab'", "1_", "..", "//line a.go:3\n", "/*line b.go:9:2*/", "//line :1\n", "//line c.go:0\n", "//go:build go1.21\n",
	"`a\r\nb`", "/* a\r\nb */", "// c\r\n", "\"\\q\"", "\"\n\"", ".5", "1.", "0b2", "1__0", "0_x", "\u2028", "\v", "\f",
}
