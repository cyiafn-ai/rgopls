// Command gobench is the benchmark of the Rust checker again, for Go's
// go/types: how long it takes for packages of constant, variable and
// type declarations, and the memory its answer holds.
//
// Each line is a case: its name, the median, the lowest and the highest
// time of one check in nanoseconds, and the work, which is the errors
// plus the names of the package. The Rust program is the example bench
// of the crate.
//
//	GOTOOLCHAIN=go1.27.0 go run .
package main

import (
	"fmt"
	"go/ast"
	"go/parser"
	"go/token"
	"go/types"
	"runtime"
	"strings"

	"rgopls.local/stopwatch"
)

const (
	// count is how many constants the large cases declare.
	count = 1000
	// many is how many constants the case of held/ declares.
	many = 100_000
)

// small is a block of ten typed constants that count up.
func small() string {
	var src strings.Builder
	src.WriteString("package p\n\nconst (\n\tA0 uint8 = iota\n")
	for at := 1; at < 10; at++ {
		fmt.Fprintf(&src, "\tA%d\n", at)
	}
	src.WriteString(")\n")
	return src.String()
}

// entry declares the constant at of a table, which is one of eight
// kinds and refers to the ones before it.
func entry(src *strings.Builder, name string, at int) {
	switch at % 8 {
	case 0:
		fmt.Fprintf(src, "const %s%d = %d*3 + 1\n", name, at, at)
	case 1:
		fmt.Fprintf(src, "const %s%d int64 = %s%d<<2 | 1\n", name, at, name, at-1)
	case 2:
		fmt.Fprintf(src, "const %s%d = \"s%d\" + \"t\"\n", name, at, at)
	case 3:
		fmt.Fprintf(src, "const %s%d = float64(%s%d) / 3\n", name, at, name, at-3)
	case 4:
		fmt.Fprintf(src, "const %s%d = %s%d == %d\n", name, at, name, at-4, at)
	case 5:
		fmt.Fprintf(src, "const %s%d uint16 = %d %% 60000\n", name, at, at)
	case 6:
		fmt.Fprintf(src, "const %s%d = 2i * %d\n", name, at, at)
	default:
		fmt.Fprintf(src, "const %s%d = ^%s%d&0xff + 'a'\n", name, at, name, at-2)
	}
}

// table is a file of n constants of eight kinds, named with name.
func table(name string, n int) string {
	var src strings.Builder
	src.WriteString("package p\n\n")
	for at := range n {
		entry(&src, name, at)
	}
	return src.String()
}

// typed is a file of n declarations of eight kinds: six types that
// refer to types before them and after them, a variable and a constant
// of such types.
func typed(n int) string {
	var src strings.Builder
	src.WriteString("package p\n\n")
	for at := range n {
		switch at % 8 {
		case 0:
			fmt.Fprintf(&src, "type T%d int\n", at)
		case 1:
			fmt.Fprintf(&src, "type T%d = []T%d\n", at, at-1)
		case 2:
			fmt.Fprintf(&src, "type T%d [4]*T%d\n", at, at+1)
		case 3:
			fmt.Fprintf(&src, "type T%d map[string]T%d\n", at, at-3)
		case 4:
			fmt.Fprintf(&src, "type T%d chan<- T%d\n", at, at-2)
		case 5:
			fmt.Fprintf(&src, "type T%d T%d\n", at, at-5)
		case 6:
			fmt.Fprintf(&src, "var x%d T%d = T%d(T%d(%d))\n", at, at-1, at-1, at-6, at)
		default:
			fmt.Fprintf(&src, "const k%d T%d = %d\n", at, at-7, at)
		}
	}
	return src.String()
}

// shaped is a file of n declarations of eight kinds: three struct
// types and a function type that refer to types before them, and four
// variables of such types, two with a comparison or a conversion as
// their value.
func shaped(n int) string {
	var src strings.Builder
	src.WriteString("package p\n\n")
	for at := range n {
		switch at % 8 {
		case 0:
			fmt.Fprintf(&src, "type S%d struct { a int; b string `json:\"b\"`; c *S%d }\n", at, at)
		case 1:
			fmt.Fprintf(&src, "type S%d struct { S%d; next *S%d; x, y float64 }\n", at, at-1, at)
		case 2:
			fmt.Fprintf(&src, "type F%d func(a, b int, rest ...string) (n int, err error)\n", at)
		case 3:
			fmt.Fprintf(&src, "type S%d struct { a [2]S%d; f F%d; _ int }\n", at, at-3, at-1)
		case 4:
			fmt.Fprintf(&src, "var v%d S%d\n", at, at-3)
		case 5:
			fmt.Fprintf(&src, "var w%d = v%d == v%d\n", at, at-1, at-1)
		case 6:
			fmt.Fprintf(&src, "var f%d func(S%d, S%d) (S%d, error)\n", at, at-6, at-5, at-3)
		default:
			fmt.Fprintf(&src, "var c%d = (func(int, int, ...string) (int, error))(F%d(nil))\n", at, at-5)
		}
	}
	return src.String()
}

// faced is a file of n declarations of eight kinds: an interface of
// two methods, two that embed the ones before, a constraint, and four
// variables of such types with an assignment, a conversion and a
// comparison as their values.
func faced(n int) string {
	var src strings.Builder
	src.WriteString("package p\n\n")
	for at := range n {
		switch at % 8 {
		case 0:
			fmt.Fprintf(&src, "type I%d interface { Read(p []byte) (n int, err error); Close() error }\n", at)
		case 1:
			fmt.Fprintf(&src, "type J%d interface { I%d; Write(p []byte) (n int, err error) }\n", at, at-1)
		case 2:
			fmt.Fprintf(&src, "type K%d interface { I%d; J%d; String() string }\n", at, at-2, at-1)
		case 3:
			fmt.Fprintf(&src, "type C%d interface { ~int | ~string | ~float64; comparable }\n", at)
		case 4:
			fmt.Fprintf(&src, "var v%d K%d\n", at, at-2)
		case 5:
			fmt.Fprintf(&src, "var w%d I%d = v%d\n", at, at-5, at-1)
		case 6:
			fmt.Fprintf(&src, "var x%d = J%d(v%d) == w%d\n", at, at-5, at-2, at-1)
		default:
			fmt.Fprintf(&src, "var y%d interface { Close() error; Read(p []byte) (n int, err error) } = w%d\n", at, at-2)
		}
	}
	return src.String()
}

// selected is a file of n declarations of eight kinds: two struct
// types, the second with the first embedded, an interface, a struct
// with a pointer to the second and the interface embedded, a variable
// of it, and three variables whose values select fields at three
// depths, through pointers, and methods of a value and of a type.
func selected(n int) string {
	var src strings.Builder
	src.WriteString("package p\n\n")
	for at := range n {
		switch at % 8 {
		case 0:
			fmt.Fprintf(&src, "type S%d struct { name string; count int; next *S%d }\n", at, at)
		case 1:
			fmt.Fprintf(&src, "type T%d struct { S%d; id int }\n", at, at-1)
		case 2:
			fmt.Fprintf(&src, "type I%d interface { Name() string; Len() int }\n", at)
		case 3:
			fmt.Fprintf(&src, "type U%d struct { *T%d; I%d; tag string }\n", at, at-2, at-1)
		case 4:
			fmt.Fprintf(&src, "var v%d U%d\n", at, at-1)
		case 5:
			fmt.Fprintf(&src, "var a%d = v%d.name + v%d.tag\n", at, at-1, at-1)
		case 6:
			fmt.Fprintf(&src, "var b%d = v%d.next.next.count + v%d.id + v%d.T%d.S%d.count\n", at, at-2, at-2, at-2, at-5, at-6)
		default:
			fmt.Fprintf(&src, "var c%d, d%d = v%d.Name, I%d.Len\n", at, at, at-3, at-5)
		}
	}
	return src.String()
}

// composed is a file of n declarations of eight kinds: two struct
// types, the second with the first embedded and a slice and a map, a
// struct literal by position, one by keys with literals inside, a
// slice of structs and a map of pointers whose elements leave their
// types out, an array that counts its elements at indices, and a
// pointer to a slice of maps of arrays.
func composed(n int) string {
	var src strings.Builder
	src.WriteString("package p\n\n")
	for at := range n {
		switch at % 8 {
		case 0:
			fmt.Fprintf(&src, "type P%d struct { x, y int; name string }\n", at)
		case 1:
			fmt.Fprintf(&src, "type Q%d struct { P%d; tags []string; by map[string]int }\n", at, at-1)
		case 2:
			fmt.Fprintf(&src, "var a%d = P%d{1, 2, \"p\"}\n", at, at-2)
		case 3:
			fmt.Fprintf(&src, "var b%d = Q%d{P%d: P%d{x: %d, name: \"q\"}, tags: []string{\"a\", \"b\", \"c\"}, by: map[string]int{\"a\": 1, \"b\": 2}}\n", at, at-2, at-3, at-3, at)
		case 4:
			fmt.Fprintf(&src, "var c%d = []P%d{{1, 2, \"a\"}, {x: 3}, {}, {name: \"d\", y: 4}}\n", at, at-4)
		case 5:
			fmt.Fprintf(&src, "var d%d = map[string]*Q%d{\"a\": {}, \"b\": {tags: nil}, \"c\": &Q%d{}}\n", at, at-4, at-4)
		case 6:
			fmt.Fprintf(&src, "var e%d = [...]int{0: 1, 5: 2, 3, 4, %d%%7 + 10: 9}\n", at, at)
		default:
			fmt.Fprintf(&src, "var f%d = &[]map[string][2]float64{{\"a\": {1, 2}}, {\"b\": {3.5, 4}, \"c\": {}}}\n", at)
		}
	}
	return src.String()
}

// declared is a file of n declarations of eight kinds: a struct type,
// a method of it by value and one by pointer, a function without a
// body, a variable of the struct, and three variables whose values are
// a method value, a method expression and the function.
func declared(n int) string {
	var src strings.Builder
	src.WriteString("package p\n\n")
	for at := range n {
		switch at % 8 {
		case 0:
			fmt.Fprintf(&src, "type T%d struct{ x int; s []string }\n", at)
		case 1:
			fmt.Fprintf(&src, "func (t T%d) M%d(a int, b ...string) {}\n", at-1, at)
		case 2:
			fmt.Fprintf(&src, "func (t *T%d) P%d(m map[string]int) {}\n", at-2, at)
		case 3:
			fmt.Fprintf(&src, "func F%d(x, y int, t T%d) (int, error)\n", at, at-3)
		case 4:
			fmt.Fprintf(&src, "var v%d T%d\n", at, at-4)
		case 5:
			fmt.Fprintf(&src, "var m%d = v%d.M%d\n", at, at-1, at-4)
		case 6:
			fmt.Fprintf(&src, "var e%d = (*T%d).P%d\n", at, at-6, at-4)
		default:
			fmt.Fprintf(&src, "var f%d func(int, int, T%d) (int, error) = F%d\n", at, at-7, at-4)
		}
	}
	return src.String()
}

// invoked is a file of n declarations of eight kinds: a variadic
// function of two results, a function of two results, a struct type, a
// method of it, two pairs of variables that share the results of a
// call, a variable that calls a method with append in an argument, and
// a pair that calls the variadic function with "...".
func invoked(n int) string {
	var src strings.Builder
	src.WriteString("package p\n\n")
	for at := range n {
		switch at % 8 {
		case 0:
			fmt.Fprintf(&src, "func F%d(x int, s ...string) (int, error)\n", at)
		case 1:
			fmt.Fprintf(&src, "func G%d() (int, string)\n", at)
		case 2:
			fmt.Fprintf(&src, "type T%d struct{ n int }\n", at)
		case 3:
			fmt.Fprintf(&src, "func (t T%d) M%d(x int, y float64) int\n", at-1, at)
		case 4:
			fmt.Fprintf(&src, "var a%d, e%d = F%d(1, \"a\", \"b\")\n", at, at, at-4)
		case 5:
			fmt.Fprintf(&src, "var b%d, c%d = G%d()\n", at, at, at-4)
		case 6:
			fmt.Fprintf(&src, "var d%d = T%d{}.M%d(len(append([]int{}, 1, 2)), 2.5)\n", at, at-4, at-3)
		default:
			fmt.Fprintf(&src, "var g%d, h%d = F%d(b%d, []string{\"x\"}...)\n", at, at, at-7, at-2)
		}
	}
	return src.String()
}

// bodied is a file of n functions whose bodies have straight-line
// statements: they declare, assign, receive a map value with ", ok",
// call the function before and return.
func bodied(n int) string {
	var src strings.Builder
	src.WriteString("package p\n\n")
	for at := range n {
		call := ""
		if at > 0 {
			call = fmt.Sprintf("\tk, e := B%d(y, s)\n\t_, _ = k, e\n", at-1)
		}
		fmt.Fprintf(&src, "func B%d(x int, s []string) (n int, err error) {\n\ty := x + 1\n\tvar z = len(s)\n\ty += z\n\ty++\n\ta, b := y, s\n\t_ = b\n\tm := map[string]int{}\n\tv, ok := m[\"k\"]\n\t_ = ok\n%s\tn = v + a\n\treturn n, nil\n}\n", at, call)
	}
	return src.String()
}

// closured is a file of n declarations of function literals: variables
// whose values are literals, one calling the one before, and functions
// whose bodies make literals that capture their variables and call
// them.
func closured(n int) string {
	var src strings.Builder
	src.WriteString("package p\n\n")
	for at := range n {
		if at%2 == 0 {
			fmt.Fprintf(&src, "var L%d = func(x int) int {\n\ty := x + 1\n\treturn y\n}\n", at)
			fmt.Fprintf(&src, "var M%d = func() int { return L%d(1) }\n", at, max(at-2, 0))
		} else {
			fmt.Fprintf(&src, "func C%d(s []int) (n int) {\n\tadd := func(v int) { n += v }\n\tadd(len(s))\n\tget := func() int { return n }\n\treturn get()\n}\n", at)
		}
	}
	return src.String()
}

// localized is a file of n functions that declare local types: a
// struct type that holds a pointer to itself, an alias of a slice of
// it, a defined type and an interface, with values of each.
func localized(n int) string {
	var src strings.Builder
	src.WriteString("package p\n\n")
	for at := range n {
		fmt.Fprintf(&src, "func D%d(x int) int {\n\ttype N struct {\n\t\tnext *N\n\t\tv    int\n\t}\n\ttype L = []N\n\ttype V int\n\ttype I interface{ m() V }\n\tvar i I\n\t_ = i\n\tl := L{{v: x}, {next: nil}}\n\tv := V(len(l))\n\treturn int(v) + l[0].v\n}\n", at)
	}
	return src.String()
}

// flowing is a file of n functions of control flow: a loop with a
// condition that continues or breaks, and a switch whose case falls
// through to the default.
func flowing(n int) string {
	var src strings.Builder
	src.WriteString("package p\n\n")
	for at := range n {
		fmt.Fprintf(&src, "func F%d(x int, s []int) int {\n\tn := 0\n\tfor i := 0; i < len(s); i++ {\n\t\tif s[i] < 0 {\n\t\t\tcontinue\n\t\t} else if s[i] > x {\n\t\t\tbreak\n\t\t}\n\t\tn += s[i]\n\t}\n\tswitch n %% 3 {\n\tcase 0:\n\t\treturn n\n\tcase 1, 2:\n\t\tn++\n\t\tfallthrough\n\tdefault:\n\t\treturn n * 2\n\t}\n}\n", at)
	}
	return src.String()
}

// labelled is a file of n functions of labels: two loops of which the
// inner one continues or breaks the outer one by its label, and a
// goto forward.
func labelled(n int) string {
	var src strings.Builder
	src.WriteString("package p\n\n")
	for at := range n {
		fmt.Fprintf(&src, "func G%d(s [][]int) int {\n\tn := 0\nRows:\n\tfor i := 0; i < len(s); i++ {\n\t\tfor j := 0; j < len(s[i]); j++ {\n\t\t\tswitch {\n\t\t\tcase s[i][j] < 0:\n\t\t\t\tcontinue Rows\n\t\t\tcase s[i][j] > 9:\n\t\t\t\tbreak Rows\n\t\t\t}\n\t\t\tn += s[i][j]\n\t\t}\n\t}\n\tif n > 100 {\n\t\tgoto Done\n\t}\n\tn *= 2\nDone:\n\treturn n\n}\n", at)
	}
	return src.String()
}

// switched is a file of n functions of type switches and select: a
// type switch with a name for the value and five clauses, and a
// select that receives, sends and has a default.
func switched(n int) string {
	var src strings.Builder
	src.WriteString("package p\n\n")
	for at := range n {
		fmt.Fprintf(&src, "func H%d(x any, in chan int, out chan string) int {\n\tn := 0\n\tswitch v := x.(type) {\n\tcase int:\n\t\tn = v\n\tcase string, []byte:\n\t\tn = len(in)\n\t\t_ = v\n\tcase error:\n\t\tn = len(v.Error())\n\tcase nil:\n\t\treturn -1\n\tdefault:\n\t\tn = 1\n\t}\n\tselect {\n\tcase w := <-in:\n\t\tn += w\n\tcase w, ok := <-in:\n\t\tif ok {\n\t\t\tn -= w\n\t\t}\n\tcase out <- \"s\":\n\t\tn++\n\tdefault:\n\t}\n\treturn n\n}\n", at)
	}
	return src.String()
}

// ranged is a file of n functions of range statements: over a slice,
// a map and the slices in it, a string, a channel, an integer and a
// function, with variables declared, and one assigned.
func ranged(n int) string {
	var src strings.Builder
	src.WriteString("package p\n\n")
	for at := range n {
		fmt.Fprintf(&src, "func R%d(s []int, m map[string][]int, str string, in chan int, seq func(yield func(int, string) bool)) int {\n\tn := 0\n\tfor i, v := range s {\n\t\tn += i * v\n\t}\n\tfor k, list := range m {\n\t\tfor _, v := range list {\n\t\t\tn += v + len(k)\n\t\t}\n\t}\n\tfor i, c := range str {\n\t\tn += i + int(c)\n\t}\n\tfor v := range in {\n\t\tn -= v\n\t}\n\tfor i := range 10 {\n\t\tn += i\n\t}\n\tfor i, name := range seq {\n\t\tn += i + len(name)\n\t}\n\tvar j int\n\tfor j = range s {\n\t}\n\treturn n + j\n}\n", at)
	}
	return src.String()
}

// called is a file of n declarations of eight kinds: a slice and a map
// that make makes, the length and capacity of the slice, a constant of
// lengths, the least of three values, a complex number, a pointer that
// new gives with a copy of the slice, and the parts of the complex
// number.
func called(n int) string {
	var src strings.Builder
	src.WriteString("package p\n\n")
	for at := range n {
		switch at % 8 {
		case 0:
			fmt.Fprintf(&src, "var s%d = make([]int, %d, 10)\n", at, at%7+1)
		case 1:
			fmt.Fprintf(&src, "var m%d = make(map[string]int, %d)\n", at, at)
		case 2:
			fmt.Fprintf(&src, "var n%d = len(s%d) + cap(s%d)\n", at, at-2, at-2)
		case 3:
			fmt.Fprintf(&src, "const l%d = len(\"abcdef\") + len([4]int{})\n", at)
		case 4:
			fmt.Fprintf(&src, "var x%d = min(n%d, len(m%d), 3)\n", at, at-2, at-3)
		case 5:
			fmt.Fprintf(&src, "var c%d = complex(float64(n%d), 1)\n", at, at-3)
		case 6:
			fmt.Fprintf(&src, "var p%d = len(new([4]int)) + copy(s%d, s%d)\n", at, at-6, at-6)
		default:
			fmt.Fprintf(&src, "var r%d = real(c%d) + imag(c%d)\n", at, at-2, at-2)
		}
	}
	return src.String()
}

// asserted is a file of n declarations of eight kinds: an interface of
// two methods, a struct that embeds it, a variable of the interface, an
// assertion to the struct, one to a pointer to it with the value that
// says whether it holds, one of any to the interface, a field of an
// assertion, and an assertion that is impossible.
func asserted(n int) string {
	var src strings.Builder
	src.WriteString("package p\n\n")
	for at := range n {
		switch at % 8 {
		case 0:
			fmt.Fprintf(&src, "type I%d interface { m(); n() int }\n", at)
		case 1:
			fmt.Fprintf(&src, "type S%d struct { I%d; x int }\n", at, at-1)
		case 2:
			fmt.Fprintf(&src, "var i%d I%d\n", at, at-2)
		case 3:
			fmt.Fprintf(&src, "var a%d = i%d.(S%d)\n", at, at-1, at-2)
		case 4:
			fmt.Fprintf(&src, "var b%d, ok%d = i%d.(*S%d)\n", at, at, at-2, at-3)
		case 5:
			fmt.Fprintf(&src, "var c%d = any(i%d).(I%d)\n", at, at-3, at-5)
		case 6:
			fmt.Fprintf(&src, "var d%d = i%d.(S%d).x\n", at, at-4, at-5)
		default:
			fmt.Fprintf(&src, "var e%d = i%d.(struct{ m int })\n", at, at-5)
		}
	}
	return src.String()
}

// indexed is a file of n declarations of eight kinds: a struct type of
// a slice, a map of arrays and a string, a variable of it, an element
// of the slice, an element of an array in the map, an element of the
// map with the value that says whether it is there, a slice of the
// string, an element of a slice with three indices, and an element of
// a slice of a constant string.
func indexed(n int) string {
	var src strings.Builder
	src.WriteString("package p\n\n")
	for at := range n {
		switch at % 8 {
		case 0:
			fmt.Fprintf(&src, "type R%d struct { xs []int; m map[string][4]byte; s string }\n", at)
		case 1:
			fmt.Fprintf(&src, "var r%d R%d\n", at, at-1)
		case 2:
			fmt.Fprintf(&src, "var a%d = r%d.xs[3]\n", at, at-1)
		case 3:
			fmt.Fprintf(&src, "var b%d = r%d.m[\"k\"][2]\n", at, at-2)
		case 4:
			fmt.Fprintf(&src, "var c%d, ok%d = r%d.m[\"a\"]\n", at, at, at-3)
		case 5:
			fmt.Fprintf(&src, "var d%d = r%d.s[1:3]\n", at, at-4)
		case 6:
			fmt.Fprintf(&src, "var e%d = r%d.xs[1:2:4][0]\n", at, at-5)
		default:
			fmt.Fprintf(&src, "var f%d = \"abcdef\"[2:][1]\n", at)
		}
	}
	return src.String()
}

// variables is a file of n variables of eight kinds that refer to
// variables before them and after them.
func variables(n int) string {
	var src strings.Builder
	src.WriteString("package p\n\n")
	for at := range n {
		switch at % 8 {
		case 0:
			fmt.Fprintf(&src, "var v%d = %d*3 + 1\n", at, at)
		case 1:
			fmt.Fprintf(&src, "var v%d int64 = int64(v%d)<<2 | 1\n", at, at-1)
		case 2:
			fmt.Fprintf(&src, "var v%d = \"s%d\" + \"t\"\n", at, at)
		case 3:
			fmt.Fprintf(&src, "var v%d = float64(v%d) / 3\n", at, at-3)
		case 4:
			fmt.Fprintf(&src, "var v%d = v%d == %d\n", at, at-4, at)
		case 5:
			fmt.Fprintf(&src, "var v%d *int = &v%d\n", at, at-5)
		case 6:
			fmt.Fprintf(&src, "var v%d any = v%d\n", at, at+1)
		default:
			fmt.Fprintf(&src, "var v%d, w%d = *v%d + 1, v%d\n", at, at, at-2, at-5)
		}
	}
	return src.String()
}

// wrong is a file of n constants, each with an error of one of three
// kinds.
func wrong(n int) string {
	var src strings.Builder
	src.WriteString("package p\n\n")
	for at := range n {
		switch at % 3 {
		case 0:
			fmt.Fprintf(&src, "const e%d int8 = %d + 1000\n", at, at)
		case 1:
			fmt.Fprintf(&src, "const e%d = undefined%d\n", at, at)
		default:
			fmt.Fprintf(&src, "const e%d = \"a\" + %d\n", at, at)
		}
	}
	return src.String()
}

// joined is a file with one constant that joins n strings.
func joined(n int) string {
	return "package p\n\nconst s = \"a\"" + strings.Repeat(" + \"a\"", n-1) + "\n"
}

// forward is a file of n constants, each of which refers to the next.
func forward(n int) string {
	var src strings.Builder
	src.WriteString("package p\n\n")
	for at := range n {
		fmt.Fprintf(&src, "const f%d = f%d + 1\n", at, at+1)
	}
	fmt.Fprintf(&src, "const f%d = 0\n", n)
	return src.String()
}

// pkg is the files of a package after the parser.
type pkg struct {
	fset  *token.FileSet
	files []*ast.File
}

// parse parses texts as gopls parses a file.
func parse(texts []string) *pkg { return parseInto(token.NewFileSet(), texts) }

// parseInto is parse for files that stand in fset.
func parseInto(fset *token.FileSet, texts []string) *pkg {
	p := &pkg{fset: fset}
	for _, text := range texts {
		file, _ := parser.ParseFile(p.fset, "p.go", text, parser.AllErrors|parser.ParseComments|parser.SkipObjectResolution)
		p.files = append(p.files, file)
	}
	return p
}

// check checks the package and records what gopls asks the checker to
// record. The answer is what the checker found and the work: the errors
// plus the names of the package.
func (p *pkg) check() (*types.Package, *types.Info, int) {
	return p.checkAt("p", known{})
}

// checkAt is check for the package at the import path path, whose
// imports importer answers.
func (p *pkg) checkAt(path string, importer types.Importer) (*types.Package, *types.Info, int) {
	errors := 0
	conf := types.Config{Error: func(error) { errors++ }, Importer: importer}
	info := &types.Info{
		Types:        map[ast.Expr]types.TypeAndValue{},
		Defs:         map[*ast.Ident]types.Object{},
		Uses:         map[*ast.Ident]types.Object{},
		Scopes:       map[ast.Node]*types.Scope{},
		FileVersions: map[*ast.File]string{},
	}
	checked, _ := conf.Check(path, p.fset, p.files, info)
	return checked, info, errors + len(checked.Scope().Names())
}

// timed times the check of the package of texts and prints the line of
// the case name.
func timed(name string, texts ...string) {
	p := parse(texts)
	stopwatch.Report(name, func() int {
		_, _, work := p.check()
		return work
	})
}

// held prints by how much the heap grows while a package of many
// constants is checked and its answer is held.
func held() {
	p := parse([]string{table("c", many)})
	before := stopwatch.Heap()
	checked, info, work := p.check()
	after := stopwatch.Heap()
	stopwatch.Weigh("held/table", after-before, work)
	runtime.KeepAlive(checked)
	runtime.KeepAlive(info)
	runtime.KeepAlive(p)
}

func main() {
	held()
	timed("check/small", small())
	timed("check/table", table("c", count))
	timed("check/errors", wrong(count))
	timed("check/joined", joined(10*count))
	timed("check/forward", forward(2*count))
	var files []string
	for file := range 20 {
		files = append(files, table(fmt.Sprintf("c%dx", file), count/5))
	}
	timed("check/files", files...)
	timed("check/vars", variables(count))
	timed("check/types", typed(count))
	timed("check/shapes", shaped(count))
	timed("check/faces", faced(count))
	timed("check/selects", selected(count))
	timed("check/literals", composed(count))
	timed("check/indexes", indexed(count))
	timed("check/asserts", asserted(count))
	timed("check/builtins", called(count))
	timed("check/funcs", declared(count))
	timed("check/calls", invoked(count))
	timed("check/bodies", bodied(count))
	timed("check/closures", closured(count))
	timed("check/locals", localized(count))
	timed("check/flow", flowing(count))
	timed("check/labels", labelled(count))
	timed("check/switches", switched(count))
	timed("check/ranges", ranged(count))
	timedImporting("check/imports", exporting(count/8), importing(count))
	timed("check/unsafes", sized(count))
	timed("check/generics", generic(count))
	timed("check/instances", instances(count))
	timed("check/aliases", aliases(count))
	timed("check/tparams", parametrized(count))
	timed("check/gcalls", genericCalls(count))
	timed("check/gmethods", genericMethods(count))
	timed("check/mtparams", grouped(ownMethods, count))
}
