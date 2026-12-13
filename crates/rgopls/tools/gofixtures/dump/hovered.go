package main

import (
	"fmt"
	"go/scanner"
	"go/token"
	"math/rand"
	"strings"

	"golang.org/x/tools/gopls/internal/protocol"
)

// defsHover is a text for the file e.go of the folder defs with
// return statements in functions of every shape: with one result
// and several, with named ones, without any, inside a function
// literal, with result types that Go prints on several lines or that
// JSON escapes, and with literals that say what they are. No comment
// has square brackets.
const defsHover = `package def

import "example.com/defs/lib"

var inE = lib.New("e").Name + lib.Other

func one() int {
	return 1
}

func pair(a, b int) (int, string) {
	if a > b {
		return a, "a" // the first
	}
	return b,
		"b"
}

func named() (n int, err error) {
	return
}

func none() {
	return
}

func nested() func() (struct {
	a int // c
	b, c string
}, map[string][]*T) {
	f := func() (x, y float64) {
		return 1, 2
	}
	_ = func() {
		return
	}
	return func() (struct {
		a    int
		b, c string
	}, map[string][]*T) {
		_ = f
		return struct {
			a    int
			b, c string
		}{}, nil
	}
}

func (t *T) wide() (<-chan int, [2]func(int) bool, interface {
	m()
}, *lib.Named, []byte, func(a, b int,
) (ok bool)) {
	return nil, [2]func(int) bool{}, nil, nil, nil, nil
}

func plain() (int, float64, string) {
	return 100, 2.5, "plain"
}
`

// hoverAt asks what an editor shows for what the file name has at
// the place at, line:character. A selection is the range of
// placeAsk.
func hoverAt(id any, name, at string, selection ...string) step {
	return placeAsk("textDocument/hover", id, name, at, "", selection...)
}

// hoverWith is a session in the folder defs whose editor names the
// formats it shows a hover in as the JSON formats, or names none
// with "", and has the settings options.
func hoverWith(formats, options string, steps ...step) []step {
	caps := `"capabilities":{}`
	if formats != "" {
		caps = `"capabilities":{"textDocument":{"hover":{"contentFormat":` + formats + `}}}`
	}
	session := viewed([]string{"defs"}, options, caps, steps...)
	session[0] = tool(typedLists(defsAll))
	return session
}

// hoverReturns are requests for the hover at the start of every
// return of text, the text of the file name, numbered from id.
func hoverReturns(id int, name, text string) []step {
	mapper := protocol.NewMapper("file:///f/d.go", []byte(text))
	var steps []step
	for at := 0; ; {
		next := strings.Index(text[at:], "return")
		if next < 0 {
			return steps
		}
		at += next
		place, err := mapper.OffsetPosition(at)
		if err != nil {
			panic(err)
		}
		steps = append(steps, hoverAt(id+len(steps), name, fmt.Sprintf("%d:%d", place.Line, place.Character)))
		at += len("return")
	}
}

// hoveredSeeds are sessions in which an editor asks for hovers: in
// every state of the session, at every return of files open and on
// disk, with and without a range, at places where gopls shows
// nothing, at places outside the file, of files of other kinds and
// files without a package, in a broken file, right after a change,
// and in every format and with every detail an editor can ask for.
// The seeds ask only where the hover is built: gopls shows something
// for nearly every name and expression, which is not.
func hoveredSeeds() [][]step {
	stop := call("s", "shutdown")
	never := `"diagnosticsDelay":"1h"`
	const d, e = "defs/d.go", "defs/e.go"
	with := func(steps ...step) []step { return hoverWith("", never, steps...) }
	at := func(needle string, off int) string { return placeOf(defsHover, needle, off) }
	ask := func(id any, needle string, off int) step { return hoverAt(id, e, at(needle, off)) }
	open := opened(1, e, "go", 1, defsHover)
	first := at("return 1\n", 0)
	span := func(needle string, from, to int) string { return at(needle, from) + "-" + at(needle, to) }
	inD := placeOf(defsD, "return t.N", 0)
	seeds := [][]step{
		// Without a view there is nothing to ask, in every state.
		{hoverAt("a", d, inD), initialize, hoverAt("b", d, inD), initialized, hoverAt("c", d, inD),
			opened(3, d, "go", 1, defsD), hoverAt("d", d, inD), shutdown, hoverAt("e", d, inD)},
		// Every return of a file on disk and of an open one, and
		// after the shutdown.
		with(append(append(hoverReturns(1, d, defsD), open), append(hoverReturns(20, e, defsHover), stop, hoverAt(90, d, inD))...)...),
		// Inside the keyword, after it, between two results, at the
		// end of the statement and after it.
		with(open, ask(2, "return 1\n", 3), ask(3, "return 1\n", 6), ask(4, "return a, \"a\"", 9), ask(5, "return b,\n", 9),
			ask(6, "return b,\n", 10), ask(7, "return b,\n", 12), ask(8, "return 1, 2", 11), ask(9, "return a, \"a\"", 13),
			ask(10, "return a, \"a\"", 14), ask(11, "return\n}\n\nfunc none", 6), ask(12, "return\n}\n\nfunc none", 7), stop),
		// The range: all zero, the statement, a part of it, the
		// keyword, more than the statement, one that ends before it
		// starts, none and null.
		with(open, hoverAt(2, e, first, "0:0-0:0"), hoverAt(3, e, first, span("return 1\n", 0, 8)),
			hoverAt(4, e, first, span("return 1\n", 0, 6)), hoverAt(5, e, first, span("return 1\n", 2, 7)),
			hoverAt(6, e, "0:0", span("return a, \"a\"", 0, 13)), hoverAt(7, e, first, span("return 1\n", -1, 8)),
			hoverAt(8, e, first, span("return 1\n", 0, 9)), hoverAt(9, e, first, span("return 1\n", 6, 0)),
			hoverAt(10, e, first, span("return a, \"a\"", 8, 10)), hoverAt(11, e, first, first+"-400:0"),
			call(12, "textDocument/hover", `{"textDocument":{"uri":"`+uriOf(e)+`"}}`),
			call(13, "textDocument/hover", `{"textDocument":{"uri":"`+uriOf(e)+`"},"position":{"line":7,"character":2},"range":null}`),
			hoverAt(14, e, first, span("return nil, [2]", 0, 6)), stop),
		// Where gopls shows nothing: keywords, brackets, operators,
		// a comment, blanks, literals that say what they are, and
		// the end of the file.
		with(open, ask(2, "package def", 0), ask(3, "import \"", 0), ask(4, "var inE", 0), ask(5, "func one", 0),
			ask(6, "{\n\treturn 1", 0), ask(7, "if a > b", 0), ask(8, "// the first", 4), ask(9, "f := func", 2),
			ask(10, "= lib.New", 0), ask(11, "\n\nfunc pair", 1), ask(12, "}\n\nfunc named", 0), ask(13, "_ = f\n", 2),
			ask(14, "1, 2\n", 0), ask(15, "struct {\n\ta int // c", 9), ask(16, "ok bool)) {", 10),
			hoverAt(17, e, placeOf(defsHover, "\"plain\"\n}\n", 10)), ask(18, "// c\n", 1),
			ask(19, "100, 2.5", 0), ask(20, "2.5, \"plain", 1), ask(21, "\"plain\"", 3),
			// A case of a switch that is none of types, and the blank
			// between a key and its value.
			hoverAt(22, d, placeOf(defsD, "case 1:", 0)), hoverAt(23, d, placeOf(defsD, "N: 1", 2)), stop),
		// Places that are not in the file.
		with(open, hoverAt(2, e, "400:0"), hoverAt(3, e, "7:200"), hoverAt(4, d, "400:0"),
			hoverAt(5, e, first, first+"-7:200"), stop),
		// Files of other kinds, files that are not there, and files
		// no package has: on disk, open, and asked about twice.
		with(hoverAt(1, "defs/f.txt", "0:0"), hoverAt(2, "defs", "0:0"), hoverAt(3, "defs/none.go", "0:0"),
			hoverAt(4, "defs/none.go", "0:0"), opened(5, "defs/o.go", "go", 1, defsHover), hoverAt(6, "defs/o.go", first),
			hoverAt(7, "defs/o.go", first), hoverAt(8, "b.go", "0:0"), hoverAt(9, "defs/go.sum", "0:0"), stop),
		// What the editor calls an open file counts before its name.
		with(opened(1, d, "plaintext", 1, defsD), hoverAt(2, d, inD),
			opened(3, "defs/f.txt", "go", 1, defsHover), hoverAt(4, "defs/f.txt", first), stop),
		// A file that does not parse.
		with(opened(1, d, "go", 1, defsBad), hoverAt(2, d, placeOf(defsBad, "return x", 0)),
			hoverAt(3, d, placeOf(defsBad, "return x", 6)), hoverAt(4, d, placeOf(defsBad, "func broken", 0)),
			hoverAt(5, d, placeOf(defsBad, "{\n\tvar x", 0)), stop),
		// Right after a change and after the file is closed again.
		with(open, ask(2, "return 1\n", 0), edited(3, e, 2, whole(strings.Replace(defsHover, "func one() int", "func one() (r rune)", 1))),
			hoverAt(4, e, first), edited(5, e, 3, whole(strings.Replace(defsHover, "func one() int", "func one()", 1))),
			hoverAt(6, e, first), shut(7, e), hoverAt(8, e, first), hoverAt(9, e, "3:0"), stop),
	}
	// Every format an editor names first, with every detail: a short
	// type, types over several lines and types that JSON escapes.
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
			seeds = append(seeds, hoverWith(format, options, open, ask(2, "return 1\n", 0),
				ask(3, "return nil, [2]", 0), ask(4, "return struct {", 0), ask(5, "return 1, 2", 0), ask(6, "return\n", 0), stop))
		}
	}
	return seeds
}

// hoverPlaces are n places of text that an editor may ask about,
// each a range: half of them in a return statement, a third at a
// token that is no name, the others anywhere.
func hoverPlaces(rng *rand.Rand, text string, n int) []protocol.Range {
	mapper := protocol.NewMapper("file:///f/d.go", []byte(text))
	fset := token.NewFileSet()
	file := fset.AddFile("d.go", -1, len(text))
	var s scanner.Scanner
	s.Init(file, []byte(text), nil, scanner.ScanComments)
	var returns, others []int
	for {
		pos, tok, _ := s.Scan()
		if tok == token.EOF {
			break
		}
		if tok == token.RETURN {
			returns = append(returns, file.Offset(pos))
		} else if tok != token.IDENT {
			others = append(others, file.Offset(pos))
		}
	}
	var places []protocol.Range
	part := func(start, end int) {
		from, err := mapper.OffsetPosition(min(start, len(text)))
		to, err2 := mapper.OffsetPosition(min(end, len(text)))
		if err == nil && err2 == nil {
			places = append(places, protocol.Range{Start: from, End: to})
		}
	}
	for range n {
		switch roll := rng.Intn(6); {
		case roll < 3 && len(returns) > 0:
			at := returns[rng.Intn(len(returns))]
			switch rng.Intn(4) {
			case 0:
				part(at, at)
			case 1:
				start := at + rng.Intn(8)
				part(start, start)
			case 2:
				part(at, at+rng.Intn(12))
			default:
				start := at + rng.Intn(14)
				part(start, start+rng.Intn(3))
			}
		case roll < 5 && len(others) > 0:
			at := others[rng.Intn(len(others))] + rng.Intn(2)
			part(at, at)
		default:
			places = append(places, highlightSelections(rng, text, 1)[0])
		}
	}
	return places
}

// hoveredSession is a session built at random in the folder defs: an
// editor that names a format or none, with a detail or none, opens,
// changes and closes the files of packages that the go command
// lists, and asks for hovers between.
func hoveredSession(rng *rand.Rand) []step {
	formats := []string{"", "", `["markdown"]`, `["plaintext","markdown"]`, `["plaintext"]`, `[]`, `["other"]`}
	kinds := []string{"", "", "", "FullDocumentation", "NoDocumentation", "SingleLine", "SynopsisDocumentation", "Structured"}
	options := `"diagnosticsDelay":"1h"`
	if kind := pick(rng, kinds); kind != "" {
		options += `,"hoverKind":"` + kind + `"`
	}
	steps := hoverWith(pick(rng, formats), options)
	names := []string{"defs/d.go", "defs/e.go", "defs/e.go", "defs/lib/l.go", "defs/o.go"}
	onDisk := map[string]string{"defs/d.go": defsD, "defs/e.go": defsE, "defs/lib/l.go": defsLib}
	texts := map[string][]string{
		"defs/d.go":     {defsD, defsD, defsBad, defsWide},
		"defs/e.go":     {defsHover, defsHover, defsHover, defsE, defsPlain},
		"defs/lib/l.go": {defsLib},
		"defs/o.go":     {defsHover, defsPlain},
	}
	version := map[string]int{}
	now := map[string]string{}
	id := 10
	for n := 2 + rng.Intn(7); n > 0; n-- {
		id += 10
		name := pick(rng, names)
		switch roll := rng.Intn(10); {
		case roll < 5:
			has, open := now[name]
			if !open {
				has = onDisk[name]
			}
			for i, at := range hoverPlaces(rng, has, 1+rng.Intn(4)) {
				start := fmt.Sprintf("%d:%d", at.Start.Line, at.Start.Character)
				if at.Start == at.End {
					steps = append(steps, hoverAt(id+i, name, start))
				} else {
					steps = append(steps, hoverAt(id+i, name, start, spanned(at)))
				}
			}
		case version[name] == 0 || roll < 6:
			version[name], now[name] = 1, typedMutated(rng, pick(rng, texts[name]), rng.Intn(3))
			steps = append(steps, opened(id, name, "go", 1, now[name]))
		case roll < 9:
			version[name]++
			now[name] = typedMutated(rng, pick(rng, texts[name]), rng.Intn(3))
			steps = append(steps, edited(id, name, version[name], whole(now[name])))
		default:
			version[name] = 0
			delete(now, name)
			steps = append(steps, shut(id, name))
		}
	}
	if rng.Intn(3) > 0 {
		steps = append(steps, call("s", "shutdown"))
	}
	return steps
}
