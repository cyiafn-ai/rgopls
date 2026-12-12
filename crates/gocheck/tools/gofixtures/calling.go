package main

import "strings"

var (
	// builtinNames are the built-in functions that a random call
	// calls, the common ones more often, and names that are none.
	builtinNames = []string{"len", "len", "len", "cap", "cap", "min", "min", "max", "max", "complex", "complex", "real",
		"imag", "make", "make", "make", "new", "new", "new", "copy", "copy", "delete", "clear", "close", "panic", "print",
		"println", "recover", "append", "(len)", "((new))", "(min)", "string", "int", "T"}
	// arities are how many arguments a built-in function wants, as
	// Go's predeclaredFuncs has them, with -1 for the ones that take
	// any number from the first on.
	arities = map[string][2]int{"len": {1, 1}, "cap": {1, 1}, "min": {1, -1}, "max": {1, -1}, "complex": {2, 2},
		"real": {1, 1}, "imag": {1, 1}, "make": {1, -1}, "new": {1, 1}, "copy": {2, 2}, "delete": {2, 2}, "clear": {1, 1},
		"close": {1, 1}, "panic": {1, 1}, "print": {0, -1}, "println": {0, -1}, "recover": {0, 0}, "append": {1, -1},
		"unsafe.Sizeof": {1, 1}, "unsafe.Alignof": {1, 1}, "unsafe.Offsetof": {1, 1}, "unsafe.Add": {2, 2},
		"unsafe.Slice": {2, 2}, "unsafe.SliceData": {1, 1}, "unsafe.String": {2, 2}, "unsafe.StringData": {1, 1},
		"unsafe.Pointer": {1, 1}}
	// madeTypes are what make and new are asked for.
	madeTypes = []string{"[]int", "[]int", "map[string]int", "map[int]T", "chan int", "<-chan int", "chan<- string", "T",
		"U", "int", "string", "[2]int", "*T", "[]T", "x", "a", "struct{}", "any", "error", "interface{ m() }", "[]byte",
		"func()", "*int", "undefined", "comparable", "map[[]int]int", "[...]int", "T[int]"}
	// calledArgs are arguments that a call of a built-in function
	// may get, besides random expressions.
	calledArgs = []string{"\"abc\"", "\"\"", "[]int{1, 2}", "[3]int{}", "map[string]int{}", "make(chan int)", "nil",
		"1", "2", "-1", "1.5", "2.0", "1i", "0i", "'a'", "x", "a", "b", "c", "d", "e", "T", "T{}", "&a", "*a", "<-a",
		"[]byte(\"ab\")", "&[2]int{}", "(*[4]int)(nil)", "int8(1)", "float32(1)", "complex64(1)", "uint(3)", "1 << 70",
		"[]string{}", "\"x\"[0]", "true", "len", "iota", "c + 1", "1e300", "float64(2)", "any(1)", "struct{}{}"}
	// calledUses are calls of built-in functions that make sense of
	// what a package may or may not declare.
	calledUses = []string{"len(\"abc\")", "len(a)", "cap(a)", "len([3]int{})", "cap([2]int{})", "len(b)", "len(c)",
		"len((*[4]int)(nil))", "min(1, 2)", "max(1, 2.5)", "min(a, b)", "max(\"a\", \"b\")", "min(1)", "max(x)",
		"complex(1, 2)", "complex(float32(1), 2)", "real(1i)", "imag(2)", "real(a)", "make([]int, 2)",
		"make(map[string]int)", "make(chan int, 1)", "make([]int, 3, 2)", "make(T, 1)", "new(int)", "new(T)", "new(1)",
		"new(a)", "copy(a, b)", "copy([]byte{}, \"ab\")", "len(new([2]int))", "cap(make([]int, 1, 5))",
		"len([10]int{}[len(a):])", "len([2]int{<-a})", "real(complex(1, 2))", "min(1, 2, 3)", "len(\"\") == 0",
		"recover()", "print()", "println(1)", "panic(1)", "close(a)", "clear(a)", "delete(b, 1)", "append(a, 1)",
		"*new(int)", "new(T).x", "make([]T, 1)[0]", "len(T{})", "len(x.(string))", "imag(a) + real(b)"}
)

// funcCallees are the functions and function values that a random
// call of a declaring package calls besides the built-in ones: the
// names of random functions and of the functions of callingDecls,
// method values and expressions, and what is no function.
var funcCallees = []string{"f", "g", "h", "k", "v", "w", "m", "x", "y", "M", "a", "T", "t.M", "t.P", "T.M", "(*T).P",
	"(&t).P", "i.m", "I.m", "fv", "(f)", "e.Error", "error.Error", "f()", "fv(1)", "T{}.M", "new(T).P"}

// funcUses are calls of functions that make sense of what
// callingDecls declare.
var funcUses = []string{"f(1)", "f(f(2))", "g()", "h()", "h(1, 2)", "h([]int{1}...)", "h(g())", "k(1)", "k(1, \"a\", \"b\")",
	"k(f(1), []string{}...)", "v()", "w(\"s\", nil)", "t.M(1)", "T.M(t, 2)", "t.P()", "(*T).P(&t, t)", "i.m(1)",
	"I.m(i, 2)", "fv(1)", "fv(1, nil, v)", "e.Error()", "f(len(g()))", "append([]int{}, f(1))", "append([]byte{}, \"ab\"...)",
	"append(h())", "len([2]int{f(1)})", "f", "t.M", "T.M"}

// callingDecls are declarations that a file of a calling and declaring
// package may add, so that its calls find functions of every shape.
var callingDecls = []string{
	"func f(x int) int",
	"func g() (int, string)",
	"func h(xs ...int) {}",
	"func k(a int, b ...string) (int, error)",
	"func v()",
	"func w(s string, i interface{ m() }) []byte",
	"type T struct{ n int }",
	"func (T) M(x int) int",
	"func (t *T) P(xs ...T) *T",
	"type I interface{ m(int) (string, bool) }",
	"var t T",
	"var i I",
	"var e error",
	"var fv func(int, ...func()) (a, b int)",
}

// called is a call of a built-in function, mostly with as many
// arguments as it wants, each made by arg, or in a declaring package
// one time in two a call of a function with up to four, or in an
// importing package one time in four a call of a function of unsafe.
func (g *generator) called(arg func() string) string {
	name := pick(g, builtinNames)
	if g.declares && g.chance(2) {
		name = pick(g, funcCallees)
	}
	unsafe := g.imports && g.chance(4)
	if unsafe {
		name = pick(g, unsafeNames)
	}
	plain := strings.Trim(name, "()")
	least, most := 0, 4
	if arity, known := arities[plain]; known {
		least, most = arity[0], arity[1]
	}
	if most < 0 {
		most = least + 2
	}
	count := least + g.random.IntN(most-least+1)
	if g.chance(10) {
		count += g.random.IntN(3) - 1
	}
	var args []string
	for place := range max(count, 0) {
		switch {
		case place == 0 && (plain == "make" || plain == "new") && !g.chance(5):
			args = append(args, pick(g, madeTypes))
		case unsafe && g.chance(2):
			args = append(args, pick(g, unsafeArgs))
		case g.chance(2):
			args = append(args, pick(g, calledArgs))
		default:
			args = append(args, arg())
		}
	}
	out := name + "(" + strings.Join(args, ", ")
	if len(args) > 0 && g.chance(20) {
		out += "..."
	}
	return out + ")"
}
