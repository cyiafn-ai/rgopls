package main

import (
	"fmt"
	"go/ast"
	"go/parser"
	"go/token"
	"strings"
)

// defsExprs is a text for the file e.go of the folder defs with an
// expression of every kind that is no name and no constant, of types
// of its own package and of a library that it imports by two names:
// the second is what a type of the library is written with. The types have what Markdown reads as markup: brackets,
// stars, underscores and arrows.
const defsExprs = `package def

import (
	lib "example.com/defs/lib"
	l "example.com/defs/lib"
)

var inE = lib.New("e").Name + lib.Other

type pair struct {
	a_b int
	p   *l.Named
}

func exprs(xs []int, m map[string]*T, c chan<- pair, v any, t *T) {
	i, j := len(xs), cap(xs)
	_ = xs[i] + xs[j] * 2
	_ = -xs[i]
	_ = *t
	_ = &pair{a_b: i, p: lib.New("p")}
	_ = (i + j)
	_ = xs[i : j]
	_ = v.(*T)
	_ = func(a int, bs ...string) (n int, err error) { return }
	_ = []pair{{}, {a_b: 1}}
	_ = map[string][]*lib.Named{"k": nil}
	_ = make(<-chan struct{ x, y float64 })
	_ = interface{ m() }(nil)
	_ = sum(xs...) + sum(i) + sum()
	_ = int64(i) < 3
	_ = m["k"].N
	_, _ = t.Method( i )
	_ = [...]string{"a", "b"}
	_ = [2]*l.Named{}
	_ = !(i > j) && true
	c <- pair{}
	flow(i, v)
	_ = (*T).Method
	_ = lib.Named.Hello
	_ = (xs)
	_ = t .N + xs[ i ]
}
`

// exprPlaces are the places of text, line:character, where the
// innermost node is an expression that is no name and no literal:
// for each such expression the first byte that no node inside it
// reaches, counting the byte after a node as reached, as gopls does.
func exprPlaces(text string) []string {
	fset := token.NewFileSet()
	file, err := parser.ParseFile(fset, "e.go", text, parser.SkipObjectResolution)
	if err != nil {
		panic(err)
	}
	offset := func(pos token.Pos) int { return fset.Position(pos).Offset }
	var places []string
	ast.Inspect(file, func(n ast.Node) bool {
		x, ok := n.(ast.Expr)
		if !ok {
			return true
		}
		switch x.(type) {
		case *ast.Ident, *ast.BasicLit:
			return true
		}
		reached := map[int]bool{}
		depth := 0
		ast.Inspect(x, func(inner ast.Node) bool {
			if inner == nil {
				depth--
				return true
			}
			if depth == 1 {
				// A node right inside: Inspect does not come back
				// for a node it is told not to enter.
				for at := offset(inner.Pos()); at <= offset(inner.End()); at++ {
					reached[at] = true
				}
				return false
			}
			depth++
			return true
		})
		for at := offset(x.Pos()); at < offset(x.End()); at++ {
			if !reached[at] {
				place := fset.Position(file.FileStart + token.Pos(at))
				places = append(places, fmt.Sprintf("%d:%d", place.Line-1, place.Column-1))
				break
			}
		}
		return true
	})
	return places
}

// hoveredExprSeeds are sessions in which an editor asks for the hover
// of expressions that are no names: at every such expression of a
// file, in every format and with every detail an editor can ask for,
// and in files that import the library by a dot, by a name before a
// blank import, and by no name.
func hoveredExprSeeds() [][]step {
	stop := call("s", "shutdown")
	never := `"diagnosticsDelay":"1h"`
	const e = "defs/e.go"
	all := func(text string) []step {
		steps := []step{opened(1, e, "go", 1, text)}
		for i, place := range exprPlaces(text) {
			steps = append(steps, hoverAt(2+i, e, place))
		}
		return append(steps, stop)
	}
	imports := "import (\n\tlib \"example.com/defs/lib\"\n\tl \"example.com/defs/lib\"\n)"
	if !strings.Contains(defsExprs, imports) {
		panic("no imports")
	}
	bare := strings.NewReplacer(imports, "import . \"example.com/defs/lib\"", "lib.", "", "l.", "")
	blank := strings.NewReplacer(imports, "import (\n\tl \"example.com/defs/lib\"\n\t_ \"example.com/defs/lib\"\n)", "lib.", "l.")
	plain := strings.NewReplacer(imports, "import \"example.com/defs/lib\"", "l.", "lib.")
	seeds := [][]step{
		hoverWith("", never, all(defsExprs)...),
		hoverWith("", never, all(bare.Replace(defsExprs))...),
		// With the kind of each expression in place of its type,
		// and with both.
		hoverWith("", never+`,"hoverKind":"SynopsisDocumentation"`, all(blank.Replace(defsExprs))...),
		hoverWith("", never+`,"hoverKind":"Structured"`, all(plain.Replace(defsExprs))...),
	}
	ask := func(id any, needle string, off int) step { return hoverAt(id, e, placeOf(defsExprs, needle, off)) }
	formats := []string{"", `["plaintext","markdown"]`, `["markdown"]`, `["plaintext"]`, `[]`, `["other","markdown"]`, `[""]`}
	kinds := []string{"", "FullDocumentation", "NoDocumentation", "SingleLine", "SynopsisDocumentation", "Structured"}
	for i, format := range formats {
		for j, kind := range kinds {
			// The last five formats with one detail each.
			if i > 1 && j != i-1 {
				continue
			}
			options := never
			if kind != "" {
				options += `,"hoverKind":"` + kind + `"`
			}
			seeds = append(seeds, hoverWith(format, options, opened(1, e, "go", 1, defsExprs),
				ask(2, "+ xs[j]", 0), ask(3, "&pair{", 0), ask(4, "func(a int", 0), ask(5, "map[string][]*lib", 0),
				ask(6, "<-chan struct{ x", 0), ask(7, "t.Method( i )", 9), ask(8, "(i + j)", 0), ask(9, "*t\n", 0), stop))
		}
	}
	return seeds
}
