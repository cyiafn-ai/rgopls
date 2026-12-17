package main

import (
	"fmt"
	"math/rand"
	"strconv"
	"strings"
)

// resolveKinds is a text for e.go with lists to split and join, with
// and without comments and a spread argument, and if statements with
// each kind of condition to invert.
const resolveKinds = `package def

import "fmt"

type pair struct{ a, b int }

func lists(a int, b string, c ...int) (x int, err error) {
	fmt.Println(a, b, len(c))
	fmt.Println(
		a,
		b,
	)
	p := pair{1, /* two */ 2}
	q := []int{
		1, 2,
		3}
	f := func(x, y int,
		z int) {}
	f(1, 2, 3)
	_ = append(c, c...)
	_ = append(c,
		c...)
	return p.a + q[0], nil
}

func conds(a, b int, ok bool, s []int, m map[int]bool) int {
	if a == b {
		return 1
	} else {
		a++
	}
	if a < b && !ok || m[a] {
		a--
	} else {
		return 2
	}
	if !(a > b) {
		return 3
	} else if ok {
		return 4
	}
	if !(a >=
		b) {
		a = 0
	} else {
		b = 0
	}
	if true {
	} else {
	}
	if f := len(s); f <= a {
		a = f
	} else {
		// comment
		b = f
		return b
	}
	if -a != b {
	} else {
		a = b
	}
	if a > 0 {
		a++
		b++
	} else {
		return 5
	}
	return a
}
`

// extractKinds is a text for e.go with expressions to extract in each
// place gopls tells apart: chains of if and else if, switches and type
// switches with init statements, for headers, clauses of a select,
// labels, function literals, local types, calls with two results,
// constants, names already taken, declarations at the top level and
// expressions over several lines. No signature has a value in it:
// gopls panics when it extracts every occurrence of one.
const extractKinds = `package def

import "example.com/defs/lib"

func exTwo(s string) (int, error) { return len(s), nil }

func exStr(v any) string { return "" }

const exLength = len("hello") + 2

var exSlice = append([]int{}, 1, 2, 3)

type exSHA [32]byte

var newVar1 = 7

var exFunc = func() int { return 1 + 2 }

var exFunc2 = func() int {
	const k = 3 * 4
	return k + 3*4
}

type exPoint struct {
	X, Y int
	name string
}

func exSig(a []int, b int) (int, error) {
	_ = a[0] + b
	return exTwo(lib.New("s").Name)
}

func exIfs(x, y int, s []int) int {
	if x > 0 {
		x = y + 1
	} else if y+1 > 2 {
		x = y + 1
	} else if z := x * 2; z > y+1 {
		return z + 1
	}
	if v := y + 1; v > 0 {
		return v * 2
	}
	for i := x + 1; i < len(s); i += y + 1 {
		x += s[i] * 2
	}
	for _, e := range s {
		x += e * 2
	}
	return x * 2
}

func exSwitch(x int, v any) int {
	switch y := x + 1; y {
	case x + 1:
		return y + 1
	case 3:
		return x + 1
	}
	switch x + 1 {
	case 1, 2:
		x = x * 2
	default:
		x = x * 2
	}
	switch w := v.(type) {
	case int:
		return w + 1
	case string:
		return len(w) + 1
	}
	switch r := exStr(v); len(r) {
	case 0:
		return len(r)
	}
	return x
}

func exScopes(n int) (int, error) {
	newVar := n * 3
	{
		a := n * 3
		{
			b := n * 3
			_ = b
		}
		_ = a
	}
	v, err := exTwo("12")
	type local struct{ v int }
	l := local{v: n * 3}
	_ = l.v + newVar
	p := exPoint{X: 1, Y: 2,
		name: "p"}
	m := map[string]int{
		"a":  1,
		"bb": 2,
	}
	q := exPoint{
		X: 1,
		Y: 2,
	}
	f := func(a, b int) int {
		return a*b + n*3
	}
	t := n*3 +
		n*4 /* four */ +
		n*5
	_, _, _, _ = p, m, q.X, t
	return f(v, 2) + len(m), err
}

func exLabels(c chan int, s []int) int {
	total := 0
loop:
	for i := range s {
		switch s[i] * 2 {
		case 0:
			break loop
		}
		total += s[i] * 2
	}
	select {
	case v := <-c:
		total += v * 2
	default:
		total += len(s) * 2
	}
	go exStr(total * 2)
	defer exStr(total * 2)
	*(&total) = total * 2
	total++
	return total * 2
}

func exConst() float64 {
	const big = 1 << 10
	x := float64(big) * 0.5
	y := !false && true
	_ = y
	_ = lib.Count*2 + lib.Count*2
	return x + 1e3 + float64(len("abc"))
}
`

// resolveFixes are the fixes of the requests of random sessions that
// resolve code actions: mostly those that are built, and some that
// are not or that gopls does not have.
var resolveFixes = []string{
	"split_lines", "split_lines", "join_lines", "join_lines",
	"invert_if_condition", "invert_if_condition",
	"extract_variable", "extract_variable", "extract_variable_all",
	"extract_variable_all", "unusedparams", "no_such_fix",
}

// resolveAt asks to resolve a code action whose data is the command
// gopls.apply_fix of the fix named fix at span of the file name, as
// actionAt writes spans.
func resolveAt(id any, name, span, fix string) step {
	args := `[` + fixArgs(name, span, fix, true) + `]`
	return resolveWith(id, `"title":"T","kind":"refactor.rewrite","data":{"title":"T","command":"gopls.apply_fix","arguments":`+args+`}`)
}

// fixArgs are the arguments of gopls.apply_fix for the fix fix at
// span, line:character or line:character-line:character, of the file
// name, whose edits gopls answers when resolve says so.
func fixArgs(name, span, fix string, resolve bool) string {
	place := func(at string) string {
		line, character, _ := strings.Cut(at, ":")
		return `{"line":` + line + `,"character":` + character + `}`
	}
	start, end, _ := strings.Cut(span, "-")
	if end == "" {
		end = start
	}
	location := `{"uri":"` + uriOf(name) + `","range":{"start":` + place(start) + `,"end":` + place(end) + `}}`
	return `{"Fix":"` + fix + `","Location":` + location + `,"ResolveEdits":` + strconv.FormatBool(resolve) + `}`
}

// resolveWith asks to resolve the code action with the members members.
func resolveWith(id any, members string) step {
	return call(id, "codeAction/resolve", `{`+members+`}`)
}

// resolvedSeeds are sessions in which an editor resolves code
// actions, in parts that each fit a file of the gate: the requests
// that test the rules of the request, the fixes of lines and ifs at
// every node of resolveKinds, and the extractions at every node of
// extractKinds.
func resolvedSeeds(part int) [][]step {
	stop := call("s", "shutdown")
	never := `"diagnosticsDelay":"1h"`
	const d, e = "defs/d.go", "defs/e.go"
	clean := opened(1000000, d, "go", 1, "package def\n")
	kinds := opened(1000001, e, "go", 1, resolveKinds)
	with := func(steps ...step) []step {
		session := viewed([]string{"defs"}, never, actionCaps, steps...)
		session[0] = tool(typedLists(defsAll))
		return session
	}
	var seeds [][]step
	if part > 0 {
		var steps []step
		fixes, text, opening := []string{"split_lines", "join_lines", "invert_if_condition"}, resolveKinds, kinds
		if part == 2 {
			// Extract one expression, also in a signature, where gopls
			// panics for every occurrence.
			fixes, text = []string{"extract_variable"}, extractKinds+"\nfunc exArr(a [4]int) {}\n"
		}
		if part >= 3 {
			fixes, text = []string{"extract_variable_all"}, extractKinds
		}
		if part >= 2 {
			opening = opened(1000001, e, "go", 1, text)
		}
		for i, fix := range fixes {
			steps = append(steps, nodeAsks(1000*(i+1), text, func(id int, span string) step { return resolveAt(id, e, span, fix) })...)
		}
		// Every occurrence takes two files of the gate.
		if part >= 3 {
			half := len(steps) / 2
			steps = [][]step{steps[:half], steps[half:]}[part-3]
		}
		for len(steps) > 0 {
			n := min(len(steps), 100)
			seeds = append(seeds, with(append([]step{clean, opening}, append(steps[:n:n], stop)...)...))
			steps = steps[n:]
		}
		return seeds
	}
	k := func(needle string, off int) string { return placeOf(resolveKinds, needle, off) }
	fixData := func(args string) string {
		return `"title":"T","data":{"title":"D","tooltip":"<tip>","command":"gopls.apply_fix","arguments":` + args + `}`
	}
	location := `{"uri":"` + uriOf(e) + `","range":{"start":{"line":6,"character":20},"end":{"line":6,"character":20}}}`
	rules := with(clean, kinds,
		resolveAt(1, e, k("a int, b", 0), "split_lines"),
		resolveWith(2, `"title":"T","kind":"refactor.rewrite"`),
		resolveWith(3, `"title":"T","data":null`),
		resolveWith(4, `"title":"T","data":"x"`),
		resolveWith(5, `"title":"T","isPreferred":true,"data":{"title":"D","command":"gopls.no_such"}`),
		resolveWith(6, `"title":"T","data":{"title":"D","command":"gopls.apply_fix"}`),
		resolveWith(7, fixData(`[{"Fix":5}]`)),
		resolveWith(8, fixData(`[ {"fix" : "split_lines", "location":`+location+`, "resolveEdits":true, "more":1} ]`)),
		resolveWith(9, fixData(`[{"Fix":"no_such_fix","Location":`+location+`,"ResolveEdits":true}]`)),
		resolveWith(10, fixData(`[{"Fix":"split_lines","Location":`+location+`,"ResolveEdits":true},1]`)),
		resolveAt(11, e, k("a int, b", 0)+"-"+k("a int, b", 400), "split_lines"),
		resolveAt(12, "defs/none.go", "0:0", "split_lines"),
		resolveAt(13, "defs/go.mod", "0:0", "split_lines"),
		resolveAt(14, d, "0:0", "split_lines"),
		resolveAt(15, e, k("fmt.Println(a, b", 0), "join_lines"),
		resolveAt(16, e, k("if a == b", 0), "split_lines"),
		resolveWith(17, `"title":"T","kind":"","data":{"title":"D","command":"gopls.apply_fix","arguments":[{"Fix":"split_lines","Location":{"uri":"`+uriOf(e)+`","range":{"start":{"line":99,"character":0},"end":{"line":99,"character":0}}},"ResolveEdits":true}]}`),
		resolveAt(18, e, k("len(c)", 0)+"-"+k("len(c)", 6), "extract_function"),
		resolveAt(19, e, k("a int, b", 0), "unusedparams"),
		resolveWith(20, `"title":"T","data":{"title":"D","command":"gopls.add_test","arguments":[`+location+`]}`),
		resolveWith(21, `"title":"T","diagnostics":[{"range":{"start":{"line":0,"character":0},"end":{"line":0,"character":0}},"message":"m"}],"data":null`),
		stop)
	return append(seeds, rules)
}

// resolvedAsks are requests to resolve code actions of random fixes
// at n random places of the file name with the text text, numbered
// from id.
func resolvedAsks(rng *rand.Rand, id int, name, text string, n int) []step {
	var steps []step
	for i, at := range highlightSelections(rng, text, n) {
		span := fmt.Sprintf("%d:%d-%d:%d", at.Start.Line, at.Start.Character, at.End.Line, at.End.Character)
		steps = append(steps, resolveAt(id+i, name, span, pick(rng, resolveFixes)))
	}
	return steps
}
