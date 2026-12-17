package main

import (
	"fmt"
	"go/ast"
	"go/parser"
	"go/token"
	"strings"

	"golang.org/x/tools/gopls/internal/protocol"
)

// actionCaps are the capabilities of an editor that resolves the
// edits of a code action, as the marker tests' editor does.
const actionCaps = `"capabilities":{"textDocument":{"codeAction":{"codeActionLiteralSupport":{"codeActionKind":{"valueSet":[""]}},"dataSupport":true,"resolveSupport":{"properties":["edit"]}}}}`

// actionAsking are the capabilities of an editor that resolves edits
// and asks the user questions for a command.
const actionAsking = `"capabilities":{"textDocument":{"codeAction":{"codeActionLiteralSupport":{"codeActionKind":{"valueSet":[""]}},"dataSupport":true,"resolveSupport":{"properties":["edit"]}}},"experimental":{"interactiveResolve":{"inputTypes":["string","bool"]}}}`

// actionKinds is a text for the file e.go of the folder defs with
// what each producer of code actions looks at: struct tags, a
// receiver, unused and variadic parameters, statements to extract,
// expressions that repeat, constants, a struct literal and a switch
// to fill, calls over lines, variables to inline and strings to
// requote. With d.go open as "package def\n" its package has no
// errors.
const actionKinds = `// Package def has what code actions look at.
package def

import (
	"example.com/defs/lib"
)

// Shape is a struct with tags.
type Shape struct {
	Name  string ` + "`json:\"name\"`" + `
	Sides int
	next  *Shape
}

// Kind is an enum.
type Kind int

const (
	Circle Kind = iota
	Square
)

// area computes.
func area(s Shape, scale int, _ bool, unused string, rest ...int) (int, error) {
	total := s.Sides * scale
	if total > 10 {
		total = total * 2
	} else {
		total = total + 1
	}
	x := s.Sides * scale
	const limit = 3 + 4
	y := limit * 2
	for _, r := range rest {
		total += r + len(s.Name)
	}
	p := Shape{Name: "p", Sides: 2}
	q := Shape{}
	switch Kind(x) {
	case Circle:
		total++
	}
	f := func(a, b int) int { return a + b }
	total += f(x, y) + twice(x,
		y)
	msg := "hello\tworld"
	raw := ` + "`raw text`" + `
	_, _, _ = msg, raw, q
	return total + p.Sides + lib.Count, nil
}

func twice(a, b int) int { return 2 * (a + b) }

func (s *Shape) Grow(by int) { s.Sides += by }

func (s Shape) Same(other Shape) bool {
	return s.Name == other.Name && s.Sides == other.Sides
}

func generic[T any](v T) T { return v }

var global = generic(3) + twice(1, 2)

func calls(a, b int) {
	var s Shape
	s.Grow(1)
	_ = s.Same(s)
	_ = generic[int](a)
	_ = global + b
	v := a
	_ = v + v
}
`

// actionMore is a text for e.go with an expression of 40 bytes, the
// length at which a title names its kind in place of its text, and a
// call over two lines.
const actionMore = `package def

import "example.com/defs/lib"

func more() int {
	a := lib.Count + lib.Count + lib.Count + 1234
	b := lib.Count + lib.Count + lib.Count + 1234
	return a + b + twice(1,
		2)
}

func twice(a, b int) int { return a + b }
`

// actionContexts are the contexts of the requests of random
// sessions that ask for code actions: mostly refactorings, which
// need no diagnostics.
var actionContexts = []string{
	`"only":["refactor"]`, `"only":["refactor"]`, `"only":["refactor"]`,
	`"only":["refactor.extract"]`, `"only":["refactor.inline"]`,
	`"only":["refactor.rewrite"]`, `"only":["source"]`,
	`"only":[""]`, `"triggerKind":2`,
}

// actionAt asks for the code actions of the file name in the range
// span, startLine:startCharacter-endLine:endCharacter, with the
// members context of the request's context.
func actionAt(id any, name, span, context string) step {
	place := func(at string) string {
		line, character, _ := strings.Cut(at, ":")
		return `{"line":` + line + `,"character":` + character + `}`
	}
	start, end, _ := strings.Cut(span, "-")
	if end == "" {
		end = start
	}
	return call(id, "textDocument/codeAction", `{"textDocument":{"uri":"`+uriOf(name)+`"},"range":{"start":`+place(start)+`,"end":`+place(end)+`},"context":{`+context+`}}`)
}

// nodeAsks are requests of ask, numbered from id, for the range of
// every node of text, each range once, and for each two statements
// that follow each other in a block.
func nodeAsks(id int, text string, ask func(id int, span string) step) []step {
	mapper := protocol.NewMapper("file:///f/d.go", []byte(text))
	fset := token.NewFileSet()
	file, err := parser.ParseFile(fset, "d.go", text, parser.ParseComments)
	if err != nil {
		panic(err)
	}
	seen := map[[2]int]bool{}
	var steps []step
	asked := func(from, to token.Pos) {
		start, end := fset.Position(from).Offset, fset.Position(to).Offset
		if seen[[2]int{start, end}] {
			return
		}
		seen[[2]int{start, end}] = true
		s, err := mapper.OffsetPosition(start)
		if err != nil {
			panic(err)
		}
		e, err := mapper.OffsetPosition(end)
		if err != nil {
			panic(err)
		}
		steps = append(steps, ask(id+len(steps), fmt.Sprintf("%d:%d-%d:%d", s.Line, s.Character, e.Line, e.Character)))
	}
	ast.Inspect(file, func(n ast.Node) bool {
		if n == nil || n == file {
			return n != nil
		}
		asked(n.Pos(), n.End())
		if block, ok := n.(*ast.BlockStmt); ok {
			for i := 1; i < len(block.List); i++ {
				asked(block.List[i-1].Pos(), block.List[i].End())
			}
		}
		return true
	})
	return steps
}

// actionedSeeds are sessions in which an editor asks for code
// actions, in three parts that each fit a file of the gate: the
// requests that test the rules of the request and the source
// actions, with editors of other abilities, a generated file and a
// package with errors; the refactorings at every node of
// actionKinds; and those at every token of it.
func actionedSeeds(part int) [][]step {
	stop := call("s", "shutdown")
	never := `"diagnosticsDelay":"1h"`
	const d, e = "defs/d.go", "defs/e.go"
	refactor := `"only":["refactor"]`
	clean := opened(1000000, d, "go", 1, "package def\n")
	kinds := opened(1000001, e, "go", 1, actionKinds)
	with := func(caps string, steps ...step) []step {
		session := viewed([]string{"defs"}, never, caps, steps...)
		session[0] = tool(typedLists(defsAll))
		return session
	}
	var seeds [][]step
	chunked := func(steps []step) {
		for len(steps) > 0 {
			n := min(len(steps), 100)
			seeds = append(seeds, with(actionCaps, append([]step{clean, kinds}, append(steps[:n:n], stop)...)...))
			steps = steps[n:]
		}
	}
	switch part {
	case 1:
		chunked(nodeAsks(1, actionKinds, func(id int, span string) step { return actionAt(id, e, span, refactor) }))
		return seeds
	case 2:
		chunked(tokenAsks(1, actionKinds, false, func(id int, at string) step { return actionAt(id, e, at, refactor) }))
		return seeds
	}
	all := `"only":[""]`
	at := func(needle string, off int) string { return placeOf(defsD, needle, off) }
	session := with(actionCaps,
		opened(1, d, "go", 1, defsD),
		actionAt(2, d, at("func sum", 0), all),
		actionAt(3, d, at("if n > 0", 0)+"-"+at("return t.N", 0), all),
		actionAt(4, d, at("\"unsafe\"", 1), all),
		actionAt(5, d, at("N, M int", 0), all),
		actionAt(6, d, at("func sum", 0), `"triggerKind":2`),
		actionAt(7, d, at("func sum", 0), ``),
		actionAt(8, d, at("len(\"x\")", 5), all),
		actionAt(9, "defs/go.mod", "0:0", all),
		stop)
	k := func(needle string, off int) string { return placeOf(actionKinds, needle, off) }
	span := func(from, to string) string { return k(from, 0) + "-" + k(to, len(to)) }
	asks := []step{clean, kinds}
	for i, context := range []string{all, `"only":["source"]`, `"only":["source.test"]`, `"only":["refactor.inline"]`, `"only":["refactor.extract.variable"]`, `"triggerKind":2`, `"triggerKind":1`, `"only":["quickfix"]`, `"only":["refactor.rewrite.fillStruct","source.doc"]`} {
		asks = append(asks,
			actionAt(10*i+1, e, k("func area", 5), context),
			actionAt(10*i+2, e, span("x := s.Sides", "limit * 2"), context),
			actionAt(10*i+3, e, k("twice(x,", 0), context),
			actionAt(10*i+4, e, span("s.Sides * scale\n\tif", "s.Sides * scale"), context),
			actionAt(10*i+5, e, k("Shape{Name", 2), context),
			actionAt(10*i+6, e, k("unused string", 2), context),
			actionAt(10*i+7, e, k("v + v", 0), context),
			actionAt(10*i+8, e, span("Name  string", "Sides int"), context))
	}
	plain := with(`"capabilities":{}`, append(append([]step{}, asks[:10]...), stop)...)
	asking := with(actionAsking, append(append([]step{}, asks[:10]...), stop)...)
	resolving := with(actionCaps, append(asks, stop)...)
	header := "// Code generated by hand. DO NOT EDIT."
	generated := opened(1000001, e, "go", 1, strings.Replace(actionKinds, "// Package def has what code actions look at.", header, 1))
	gen := with(actionCaps, append([]step{clean, generated}, append(asks[2:10], stop)...)...)
	broken := with(actionCaps, kinds,
		actionAt(1, e, k("unused string", 2), all),
		actionAt(2, e, k("a, b int) {", 0), all),
		actionAt(3, e, k("rest ...int", 1), all),
		stop)
	m := func(needle string, off int) string { return placeOf(actionMore, needle, off) }
	forty := "lib.Count + lib.Count + lib.Count + 1234"
	more := with(actionCaps, clean, opened(1000001, e, "go", 1, actionMore),
		actionAt(1, e, m(forty, 0)+"-"+m(forty, len(forty)), `"only":["refactor.extract"]`),
		actionAt(2, e, m("twice(1,", 0)+"-"+m("\t\t2)", 4), `"only":["refactor.inline"],"triggerKind":2`),
		actionAt(4, e, m("twice(1,", 0), `"only":["refactor.inline"],"triggerKind":2`),
		actionAt(3, e, m("twice(1,", 0)+"-"+m("\t\t2)", 4), `"triggerKind":1`),
		stop)
	return append(seeds, session, plain, asking, resolving, gen, broken, more)
}
