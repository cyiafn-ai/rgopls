package main

import (
	"fmt"
	"regexp"
	"strings"
)

// tokenedText is a file of the package of defs with a token of every
// kind gopls tells: doc links that name something and some that do
// not, directives, every keyword and operator, format strings, strings
// over several lines, names that shadow others, labels and type
// parameters.
const tokenedText = `// Package def has tokens. See [T], [T.Method], [lib.Named], [*E],
// [lib], [l2.Named.Hello], [Missing], [T.Missing], [unexported], [Alias.Method],
// [a.b.c.d], [Num], [Count] and [_x].
//
// [go]: https://go.dev
// [T]: h://not.a.url
// [E]:   mailto://x
/* A block [T]
   over [lib.New] lines */
package def

import (
	l2 "example.com/defs/lib"
	_ "example.com/defs/lib"
)

//go:noinline
//go:unknown directive
//go:linkname here there.x
//go:embed
//go:build

const (
	Big   = 1 << 10
	Str   = "s" + "é"
	Imag  = 1.5i
	Rune  = 'x'
	Truth = Big > 2
)

var global, other = map[string][]int{}, make(chan<- int)

type Gen[P any, Q ~int | ~string] struct {
	f P
	g []Q
	h [Big]Q
}

type Face interface {
	Do(x int) (y bool)
	l2.Faced
}

type Fn func(a, b int) (c error)

type Al = Gen[int, int]

func printf(format string, args ...any) {}

func uses[P any](p P, ch <-chan int, ch2 chan<- int, ptr *int, fn func(int) error, ch3 <-chan <-chan int) (r int) {
	var shadow = 1
	{
		shadow := shadow + 1
		_ = shadow
		var p = 2
		_ = p
	}
	for i := 0; i < 3; i++ {
		if i > 1 {
			break
		} else if i == 0 {
			continue
		} else {
			goto end
		}
	}
end:
	for k, v := range global {
		_, _ = k, v
	}
	for range 3 {
	}
	switch x := any(p).(type) {
	case int, string:
		_ = x
	default:
	}
	switch y := 1; y {
	case 1:
		fallthrough
	default:
	}
	select {
	case v := <-ch:
		ch2 <- v
	default:
	}
	defer func() {}()
	go func() {}()
	printf("%d and %[1]s %% %*d %-5.2f\n", 1, 2, 3, 4.5)
	printf("no directive", 1)
	printf("%!", 1)
	printf("bad %[3", 1)
	printf("esc\t%v\u00e9%s", 1, "x")
	printf(` + "`raw %v`" + `, 1)
	s := ` + "`multi\n\tline é\n\tstring`" + `
	_ = s + Str
	var g Gen[int, string]
	g.f++
	r -= len(g.g) + cap(g.g)
	r = r &^ 1
	_ = &g
	_ = !Truth
	_ = Fn(nil)
	_ = Al{}
	_ = l2.Named{}.Hello
	var e error = nil
	_ = e
	t := T{}
	_ = t.Method
	_ = unknownName + undefined.field
	_ = []int{1, 2}[1:2:2]
	return len(global) + *ptr
}

func (Gen[P, Q]) method(q Q) P {
	var zero P
	return zero
}

func unexported() {}
`

// tokenedBroken is a broken file of the package: what gopls finds of
// it after its repair.
const tokenedBroken = "package def\n\nfunc broken( {\n\tvar x int\n\treturn x.y\n}\n\nvar z = sum(1) +\n\ntype U struct{ a b c }\n\nfunc (u U) m() { u. }\n"

// tokenedUnknown is a file of the package whose names declare and
// use nothing, in each place gopls's unkIdent tells apart, and whose
// comment has doc links and link definitions, and an alias of an
// instance that only the walk for tokens expands.
const tokenedUnknown = "package def\n\n// V and W name what nothing declares: [V] and [nowhere.Name].\n//\n// [V]: plain words\n// [W]: https://go.dev\n\ntype V Undef1\ntype W = Undef2\n\ntype Pair[P any, Q ~int | ~string] struct {\n\tf P\n\tg []Q\n}\n\ntype Twin = Pair[int, int]\n\nvar (\n\tk Undef3\n\tm = undef4 + 1\n)\n\nfunc unknowns(p any) {\n\tswitch v := undef5.(type) {\n\tcase Undef6:\n\t\t_ = v\n\t}\n\t_ = p.(Undef7)\n\t_ = undef8(1)\n\t_ = undef9[2]\n\t_ = [undef10]int{}\n\t_ = map[Undef11]int{}\n\t_ = Undef12{}\n\t_ = undef13.sel\n\tundef14.call()\n\tundef15++\n\tn := undef16\n\tfor range undef17 {\n\t}\n\tgoto missing\n}\n"

// tokenedBrokenLib is the library with a string inside a method name,
// whose repair starts two tokens at one place and Go's unstable sort decides
// their order.
const tokenedBrokenLib = "// Package lib is a library.\npackage lib\n\n// Named has a name.\ntype Named struct{ Name string }\n\n// Hello greets.\nfunc (n Named) Hel\"s\"lo() string { return \"hello \" + n.Name }\n\n// Count counts.\nvar Count, é, /*😀*/ Other = 1, \"\", 2\n\n// New makes one.\nfunc New(name string) *Named { return &Named{Name: name} }\n"

// tokenTypes and tokenModifiers are what VS Code's Go extension asks
// for, as gopls's marker tests do.
const (
	tokenTypes     = `["namespace","type","class","enum","interface","struct","typeParameter","parameter","variable","property","enumMember","event","function","method","macro","keyword","modifier","comment","string","number","regexp","operator","label"]`
	tokenModifiers = `["declaration","definition","readonly","static","deprecated","abstract","async","modification","documentation","defaultLibrary","interface","struct","signature","pointer","array","map","slice","chan","string","shadowing","number","bool","invalid","format"]`
)

// tokenCaps are the capabilities of an editor that takes the token
// types and modifiers types and mods.
func tokenCaps(types, mods string) string {
	return `"capabilities":{"textDocument":{"semanticTokens":{"tokenTypes":` + types + `,"tokenModifiers":` + mods + `}}}`
}

// tokensFull asks for the tokens of the file name.
func tokensFull(id any, name string) step {
	return call(id, "textDocument/semanticTokens/full", `{"textDocument":{"uri":"`+uriOf(name)+`"}}`)
}

// tokensRange asks for the tokens of the range
// startLine:startCharacter-endLine:endCharacter of the file name.
func tokensRange(id any, name, selection string) step {
	start, end, _ := strings.Cut(selection, "-")
	place := func(at string) string {
		line, character, _ := strings.Cut(at, ":")
		return `{"line":` + line + `,"character":` + character + `}`
	}
	return call(id, "textDocument/semanticTokens/range", `{"textDocument":{"uri":"`+uriOf(name)+`"},"range":{"start":`+place(start)+`,"end":`+place(end)+`}}`)
}

// tokensMethod names the random sessions that ask for semantic
// tokens, of whole files or of ranges.
const tokensMethod = "textDocument/semanticTokens"

// resultID is the result id of an answer with tokens: the time.
var resultID = regexp.MustCompile(`"resultId":"[^"]*"`)

// untimed is body without the time in its result id.
func untimed(body string) string {
	return resultID.ReplaceAllLiteralString(body, `"resultId":"$TIME"`)
}

// tokenRanges asks for the tokens of each line of text, of the parts
// between two lines, of a part that starts inside a name and of
// places outside the file, numbered from id.
func tokenRanges(id int, name, text string) []step {
	lines := strings.Count(text, "\n")
	var steps []step
	ask := func(selection string) {
		steps = append(steps, tokensRange(id+len(steps), name, selection))
	}
	for line := 0; line < lines; line++ {
		ask(fmt.Sprintf("%d:0-%d:0", line, line+1))
		ask(fmt.Sprintf("%d:3-%d:7", line, line+2))
	}
	ask(fmt.Sprintf("0:0-%d:0", lines))
	ask(fmt.Sprintf("0:0-%d:0", lines+5))
	ask("2:400-3:0")
	ask("3:0-2:0")
	return steps
}

// tokenedSeeds are sessions in which an editor asks for semantic
// tokens of whole files and of parts of them: with first, the first
// four texts, else the others, and then the tokens of a file with
// settings that turn kinds and modifiers off or the tokens off, for
// editors that take fewer kinds or none, and of files on disk, of
// other kinds and of packages gopls makes up.
func tokenedSeeds(first bool) [][]step {
	const d, e, l = "defs/d.go", "defs/e.go", "defs/lib/l.go"
	on := `"diagnosticsDelay":"1h","semanticTokens":true`
	all := tokenCaps(tokenTypes, tokenModifiers)
	with := func(options, caps string) func(steps ...step) []step {
		return func(steps ...step) []step {
			session := viewed([]string{"defs"}, options, caps, steps...)
			session[0] = tool(typedLists(defsAll))
			return session
		}
	}
	texts := []struct{ name, text string }{
		{e, tokenedText}, {e, tokenedBroken}, {e, implKinds}, {e, implAcross},
		{l, implLib}, {d, defsD}, {e, defsMore}, {e, defsWide}, {e, tokenedUnknown}, {l, tokenedBrokenLib},
	}
	if first {
		texts = texts[:4]
	} else {
		texts = texts[4:]
	}
	var seeds [][]step
	for _, one := range texts {
		opens := []step{opened(1, one.name, "go", 1, one.text)}
		asks := append([]step{tokensFull(2, one.name)}, tokenRanges(3, one.name, one.text)...)
		seeds = append(seeds, inHundreds(with(on, all), opens, asks)...)
	}
	if first {
		return seeds
	}
	open := opened(1, e, "go", 1, tokenedText)
	shut := call("s", "shutdown")
	settings := []string{
		`"diagnosticsDelay":"1h"`,
		on + `,"noSemanticString":true,"noSemanticNumber":true`,
		on + `,"semanticTokenTypes":{"keyword":false,"comment":false,"variable":true,"nonsense":false}`,
		on + `,"semanticTokenModifiers":{"definition":false,"readonly":false,"format":true}`,
	}
	for _, options := range settings {
		seeds = append(seeds, with(options, all)(open, tokensFull(2, e), tokensRange(3, e, "40:0-60:0"), shut))
	}
	caps := []string{
		`"capabilities":{}`,
		tokenCaps(`["keyword","variable","label","nonsense"]`, `["definition","shadowing"]`),
		tokenCaps(`["comment","string","number","operator"]`, `[]`),
	}
	for _, caps := range caps {
		seeds = append(seeds, with(on, caps)(open, tokensFull(2, e), tokensRange(3, e, "0:0-20:0"), shut))
	}
	// Files on disk, of other kinds and without a view.
	seeds = append(seeds, with(on, all)(
		tokensFull(1, d), tokensFull(2, l), tokensFull(3, "defs/go.mod"), tokensFull(4, "defs/nothing.txt"),
		tokensFull(5, "defs/missing.go"), tokensFull(6, "defs/builtin/builtin.go"), tokensFull(7, "defs/unsafe/unsafe.go"),
		tokensRange(8, d, "0:0-1000:0"), shut))
	return seeds
}
