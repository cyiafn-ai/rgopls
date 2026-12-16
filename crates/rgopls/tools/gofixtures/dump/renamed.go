package main

import (
	"encoding/json"
	"regexp"
	"sort"
	"strconv"
	"strings"
)

// renameKinds is a text for the file e.go of the folder defs with
// what gopls renames inside one package: parameters, results and
// locals that shadow one another, labels, unexported names of the
// package with doc comments and a directive, fields of a named and
// of an anonymous struct, an embedded field and a promoted one,
// receivers, a type switch, type parameters, imports with and without
// a name and a blank one, doc links to an imported package, init and
// the built-ins.
const renameKinds = `// Package def is documented in this file, which uses [lib.Named].
package def

import (
	"example.com/defs/lib"
	other "example.com/defs/lib"
	_ "unsafe"
)

// See [lib.Named] and [other.New], [*lib.Named.Hello], [lib.Count]: and [lib.é][lib.New].
var inE = len(msg) + int(size)

// counter counts: counter is a counter, not acounter or counter2.
//
//go:noinline
func counter(start int, Step int) (total int) {
	// total starts here; total is shadowed below.
	total = start
	for i := 0; i < 3; i++ {
		total := total + i
		_ = total
	}
	{
		// next is the next total.
		next := total + Step
		total = next
	}
	return total
}

func shadows(a, b int) int {
	inner := func(a int) int { return a + b }
	if b := a; b > 0 {
		return inner(b) + a
	}
	var x = a
	{
		y := x
		x := y
		_ = x
	}
	return x + b
}

func labelled() {
top:
	for {
	next:
		for {
			break top
			continue next
		}
	}
}

type pair struct {
	left, right int
	// tag is documented.
	tag string
	*point
	lib.Named
}

type point struct{ x, y int }

func (p pair) sum2() int { return p.left + p.right + p.x }

func (p *pair) swap() { p.left, p.right = p.right, p.left }

func (q pair) show() string { return q.tag + q.Name }

func (pair) none() {}

var anon = struct{ a, b int }{a: 1, b: 2}

var limit, ratio = 10, 0.5

const (
	small = iota
	large
)

type number int

func init() { _ = limit }

func use() {
	pr := pair{left: 1, tag: "t"}
	_ = pr.y + pr.point.x + anon.a + int(ratio) + small + large
	_ = number(3)
	var v any = pr
	switch w := v.(type) {
	case pair:
		_ = w.left
	case *point, nil:
		_ = w
	}
	_ = lib.New("x")
	_ = other.Count
	_ = counter(1, 2)
}

func generic[K comparable, V any](m map[K]V, _ int, _ func(int)) (keys []K) {
	for k := range m {
		keys = append(keys, k)
	}
	return keys
}

func builtins() {
	_ = len("a") + cap([]int{})
	var err error = nil
	_ = err
}
`

// renameMore is a second text for the file e.go, with what the
// renamings of renameKinds leave out: a named import with a doc
// comment, an exported function with an exported parameter, fields
// that a renaming makes ambiguous, a field of a generic type used
// through an instance, an embedded field whose type a renaming would
// give a taken name, receivers of three methods, functions without
// parameter names, two uses that a renaming would shadow, comments
// above an assignment and a definition, and a doc comment with a
// directive and words beside the name.
const renameMore = `// Package def has more to rename.
package def

// named is lib under another name.
import named "example.com/defs/lib"

import "unsafe"

var inE = named.Count + int(unsafe.Sizeof(0))

// Wrapped is exported, and so is its parameter Name.
func Wrapped(Name int) int { return Name }

type both struct {
	left
	right
}

type left struct{ z int }

type right struct{ y int }

var _ = both{}.z

var _ = both{}.y

type box[V any] struct{ item V }

var boxed = box[int]{item: 1}.item

type holder struct {
	*counted
}

type counted struct{ n int }

var limit = 1

func (h holder) one() int { return h.n }

func (r holder) two() int { return r.n + limit }

func (h *holder) three() {}

func unnamed(int, string) {}

func blanks(_0 int, _ string) {}

func shadowed() int {
	v := 1
	{
		w := v
		v := w + v
		_ = v
	}
	return v
}

func twice() int {
	a := 1
	{
		b := 2
		_ = a + b
		_ = a
	}
	return a
}

func notes() int {
	// count is set here.
	count := 1
	// count is set again.
	count = 2
	// count is set with x.
	x, count := 0, 3
	return count + x
}

// keep keeps keep_ and _keep and keepé, not keeps.
//
//go:noinline keep
func keep() { keep() }
`

// renameAt asks to rename what the file name has at the place at,
// line:character, to newName. A selection is the range of placeAsk.
func renameAt(id any, name, at, newName string, selection ...string) step {
	return placeAsk("textDocument/rename", id, name, at, `,"newName":`+quote(newName), selection...)
}

// prepareAt asks whether what the file name has at the place at,
// line:character, can be renamed. A selection is the range of
// placeAsk.
func prepareAt(id any, name, at string, selection ...string) step {
	return placeAsk("textDocument/prepareRename", id, name, at, "", selection...)
}

// renameNames are the new names the random sessions rename to: names
// of the folder defs, so that some renamings conflict, and others.
var renameNames = []string{"renamed", "x", "total", "inE", "T", "lib", "init", "N", "sum", "_", "1x", "func", "é", "outer", "msg", "Named"}

// renamedSeeds are sessions in which an editor asks whether it can
// rename and renames, in four parts that each fit a file of the gate:
// whether it can at every token of the files of the folder defs and
// of renameKinds, and renames that conflict, with the package's test
// variant, with ranges, and of files of other kinds; renames at every
// token of renameKinds to a new name; to the name x, which some
// renamings conflict with; and at every token of the file d.go.
func renamedSeeds(part int) [][]step {
	stop := call("s", "shutdown")
	never := `"diagnosticsDelay":"1h"`
	const d, e, l = "defs/d.go", "defs/e.go", "defs/lib/l.go"
	var seeds [][]step
	chunked := func(packages string, first []step, steps []step) {
		for len(steps) > 0 {
			n := min(len(steps), 100)
			seeds = append(seeds, defsWith(packages, never, append(append([]step{}, first...), append(steps[:n:n], stop)...)...))
			steps = steps[n:]
		}
	}
	prepared := func(id int, name, text string) []step {
		return tokenAsks(id, text, true, func(id int, at string) step { return prepareAt(id, name, at) })
	}
	renamed := func(id int, name, text, newName string) []step {
		return tokenAsks(id, text, true, func(id int, at string) step { return renameAt(id, name, at, newName) })
	}
	open := []step{opened(1, e, "go", 1, renameKinds)}
	switch part {
	case 1:
		chunked(defsAll, open, renamed(2, e, renameKinds, "renamed"))
		return seeds
	case 2:
		chunked(defsAll, open, renamed(2, e, renameKinds, "x"))
		return seeds
	case 3:
		chunked(defsAll, nil, renamed(1, d, defsD, "renamed"))
		return append(seeds, renamedMore()...)
	}
	chunked(defsAll, open, prepared(2, e, renameKinds))
	chunked(defsAll, nil, append(prepared(1, d, defsD), prepared(1000, l, defsLib)...))
	at := func(needle string, off int) string { return placeOf(renameKinds, needle, off) }
	conflicts := []step{
		renameAt(2, e, at("Step int", 0), "start"),
		renameAt(3, e, at("total := total", 0), "i"),
		renameAt(4, e, at("a, b int", 0), "b"),
		renameAt(5, e, at("inner :=", 0), "x"),
		renameAt(6, e, at("y := x", 0), "x"),
		renameAt(7, e, at("b := a", 0), "a"),
		renameAt(8, e, at("b int) int", 0), "inner"),
		renameAt(9, e, at("next:", 0), "top"),
		renameAt(10, e, at("left, right", 0), "right"),
		renameAt(11, e, at("left, right", 0), "sum2"),
		renameAt(12, e, at("tag string", 0), "x"),
		renameAt(13, e, at("a, b int }", 0), "b"),
		renameAt(48, e, at("a, b int }", 3), "a"),
		renameAt(14, e, at("*point\n", 1), "spot"),
		renameAt(15, e, at("pr.point", 3), "spot"),
		renameAt(16, e, at("lib.Named\n}", 4), "Named2"),
		renameAt(17, e, at("p pair) sum2", 0), "self"),
		renameAt(18, e, at("p.left + p.right", 0), "self"),
		renameAt(19, e, at("\"example.com/defs/lib\"\n\tother", 0), "lib2"),
		renameAt(20, e, at("other \"", 0), "lib"),
		renameAt(21, e, at("other \"", 0), "init"),
		renameAt(22, e, at("\"example.com/defs/lib\"\n\tother", 0), "limit"),
		renameAt(23, e, at("_ \"unsafe\"", 0), "u"),
		renameAt(24, e, at("func use", 5), "init"),
		renameAt(25, e, at("func counter", 5), "init"),
		renameAt(26, e, at("limit, ratio", 0), "init"),
		renameAt(27, e, at("limit, ratio", 0), "ratio"),
		renameAt(28, e, at("small = iota", 0), "lib"),
		renameAt(29, e, at("type number", 5), "pair"),
		renameAt(30, e, at("w := v", 0), "v"),
		renameAt(31, e, at("K comparable", 0), "V"),
		renameAt(32, e, at("len(\"a\")", 0), "size"),
		renameAt(33, e, at("nil\n", 0), "none"),
		renameAt(34, e, at("error = nil", 0), "fault"),
		renameAt(35, e, at("limit, ratio", 0), "1x"),
		renameAt(36, e, at("limit, ratio", 0), "func"),
		renameAt(37, e, at("limit, ratio", 0), "_"),
		renameAt(38, e, at("limit, ratio", 0), ""),
		renameAt(39, e, at("limit, ratio", 0), "é"),
		renameAt(40, e, at("limit, ratio", 0), "a b"),
		renameAt(41, e, at("limit, ratio", 0), "limit"),
		renameAt(42, e, at("counts: counter", 9), "count"),
		renameAt(43, e, at("next is", 4), "following"),
		renameAt(44, e, at("lib.Named] and", 4), "Named"),
		renameAt(45, e, at("func counter", 0), "func(a int)"),
		renameAt(46, e, at("pr := pair", 0), "inE"),
		renameAt(47, e, at("x, y int", 0), "left"),
		stop,
	}
	seeds = append(seeds, defsWith(defsAll, never, append(open, conflicts...)...))
	lines := strings.Count(renameKinds, "\n")
	span := func(needle string, from, to int) string { return at(needle, from) + "-" + at(needle, to) }
	seeds = append(seeds, defsWith(defsTested(), never, opened(1, e, "go", 1, renameKinds),
		// The test variant of the package, which renames in the test file too.
		renameAt(2, d, placeOf(defsD, "func sum", 5), "add"),
		renameAt(3, e, at("var inE", 4), "fromE"),
		prepareAt(4, d, placeOf(defsD, "func sum", 5)),
		// Ranges over several nodes, over a keyword and blanks.
		prepareAt(5, e, at("type pair", 0), span("type pair", 0, 9)),
		renameAt(6, e, at("type pair", 5), "couple", span("type pair", 5, 9)),
		prepareAt(7, e, at("func use", 0), span("func use", 0, 4)),
		prepareAt(8, e, at("func use", 2), span("func use", 2, 6)),
		prepareAt(9, e, "0:0", "0:0-"+strconv.Itoa(lines+3)+":0"),
		renameAt(10, e, at("func use", 0), "renamed", span("func use", 0, 4)),
		// Files of other kinds, and one the go command did not list.
		prepareAt(11, "defs/go.mod", "0:3"), renameAt(12, "defs/a.s", "0:0", "x"),
		prepareAt(13, "defs/lib/../e.go", at("package def", 9)),
		renameAt(14, "defs/lib/../e.go", at("var inE", 4), "x"),
		prepareAt(15, e, at("package def", 9)), renameAt(16, e, at("package def", 9), "deff"),
		stop))
	return seeds
}

// someUse is the place of the use that a conflict of gopls names
// where a renaming would make a name unexported: it takes any use,
// in the order of a map.
var someUse = regexp.MustCompile(`\\n[^\\"]*:[0-9]+:[0-9]+:\\tbreaking references`)

// steadyRename is the answer body to a rename with the use named in
// such a conflict written $USE, and with the changes in the order of
// their files.
func steadyRename(body string) string {
	return sortedChanges(someUse.ReplaceAllString(body, `\n$$USE:\tbreaking references`))
}

// sortedChanges is body with the changes of a workspace edit in the
// order of their files, if it is an answer with some: gopls lists
// them in the order of a map. Each change keeps its text.
func sortedChanges(body string) string {
	const open = `"documentChanges":[`
	var answer struct {
		Result struct {
			DocumentChanges []json.RawMessage `json:"documentChanges"`
		} `json:"result"`
	}
	at := strings.Index(body, open)
	if at < 0 || json.Unmarshal([]byte(body), &answer) != nil {
		return body
	}
	changes := answer.Result.DocumentChanges
	uri := func(change json.RawMessage) string {
		var edit struct {
			TextDocument struct {
				URI string `json:"uri"`
			} `json:"textDocument"`
		}
		json.Unmarshal(change, &edit)
		return edit.TextDocument.URI
	}
	texts := make([]string, len(changes))
	length := 0
	for i, change := range changes {
		texts[i] = string(change)
		length += len(change) + 1
	}
	// gopls puts the renamings and deletions of files and directories
	// after the edits, in an order of its own, which stays.
	sort.SliceStable(texts, func(i, j int) bool {
		a, b := uri(json.RawMessage(texts[i])), uri(json.RawMessage(texts[j]))
		return a != "" && (b == "" || a < b)
	})
	start := at + len(open)
	end := start + length - 1
	if end > len(body) || body[end] != ']' {
		return body
	}
	return body[:start] + strings.Join(texts, ",") + body[end:]
}

// renamedMore are the sessions with the text renameMore, one with a
// broken function after it, and one whose editor can rename files and
// asks at the package clauses of a library and of the package at the
// module's root.
func renamedMore() [][]step {
	stop := call("s", "shutdown")
	never := `"diagnosticsDelay":"1h"`
	const e = "defs/e.go"
	at := func(needle string, off int) string { return placeOf(renameMore, needle, off) }
	more := defsWith(defsAll, never, opened(1, e, "go", 1, renameMore),
		renameAt(2, e, at("named \"", 0), "lib"),
		renameAt(3, e, at("named \"", 0), "two"),
		renameAt(4, e, at("Name int", 0), "Value"),
		renameAt(5, e, at("z int", 0), "y"),
		renameAt(6, e, at("item: 1}.item", 9), "thing"),
		renameAt(7, e, at("item V", 0), "thing"),
		renameAt(8, e, at("*counted\n", 1), "limit"),
		renameAt(9, e, at("h holder) one", 0), "r"),
		renameAt(10, e, at("r holder", 0), "h"),
		prepareAt(11, e, at("func unnamed", 0)),
		prepareAt(12, e, at("func blanks", 0)),
		renameAt(13, e, at("w := v", 0), "v"),
		renameAt(14, e, at("v := w", 0), "w"),
		renameAt(15, e, at("return count", 7), "total"),
		renameAt(16, e, at("count := 1", 0), "total"),
		renameAt(17, e, at("count = 2", 0), "total"),
		renameAt(18, e, at("func keep", 5), "hold"),
		renameAt(19, e, at("keep() }", 0), "hold"),
		renameAt(20, e, at("a := 1", 0), "b"),
		renameAt(21, e, at("*counted\n", 1), "tally"),
		renameAt(22, e, at("count is set again", 0), "total"),
		renameAt(23, e, at("count is set here", 0), "total"),
		renameAt(24, e, at("noinline keep", 9), "hold"),
		renameAt(25, e, at("keep keeps", 0), "hold"),
		renameAt(26, e, at("named is lib", 0), "two"),
		stop)
	broken := renameMore + "\nfunc broken( {\n\tvar x int\n\treturn x\n}\n"
	bad := defsWith(defsAll, never, opened(1, e, "go", 1, broken),
		renameAt(2, e, placeOf(broken, "var x", 4), "y"),
		renameAt(3, e, placeOf(broken, "return x", 7), "y"),
		prepareAt(4, e, placeOf(broken, "func broken", 0)),
		renameAt(5, e, at("count := 1", 0), "total"),
		stop)
	files := `"capabilities":{"workspace":{"workspaceEdit":{"resourceOperations":["rename"]}}}`
	clauses := viewed([]string{"defs"}, never, files,
		opened(1, e, "go", 1, renameMore),
		prepareAt(2, "defs/lib/l.go", placeOf(defsLib, "package lib", 9)),
		prepareAt(3, e, at("package def", 9)),
		prepareAt(4, "defs/lib/l.go", placeOf(defsLib, "package lib", 0)),
		stop)
	clauses[0] = tool(typedLists(defsAll))
	return [][]step{more, bad, clauses}
}
