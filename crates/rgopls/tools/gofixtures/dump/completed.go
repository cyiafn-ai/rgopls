package main

import (
	"fmt"
	"go/parser"
	"go/token"
	"math/rand"
	"strconv"
	"strings"

	"golang.org/x/tools/gopls/internal/protocol"
)

// completeCaps are the capabilities of editors that ask for
// completions: none, snippets, insert-and-replace edits, label
// details, tags, the deprecated flag and documentation formats.
var completeCaps = []string{
	`"capabilities":{}`,
	`"capabilities":{"textDocument":{"completion":{"completionItem":{"snippetSupport":true}}}}`,
	`"capabilities":{"textDocument":{"completion":{"completionItem":{"snippetSupport":true,"insertReplaceSupport":true,"tagSupport":{"valueSet":[1]}}}}}`,
	`"capabilities":{"textDocument":{"completion":{"completionItem":{"labelDetailsSupport":true,"deprecatedSupport":true,"documentationFormat":["markdown"]}}}}`,
	`"capabilities":{"textDocument":{"completion":{"completionItem":{"snippetSupport":true,"insertReplaceSupport":true,"labelDetailsSupport":true,"documentationFormat":["plaintext"]}}}}`,
}

// completeOptions are settings that change what gopls completes. Every
// session has no budget, so that how fast gopls is does not change its
// answer, and no completion of packages the file does not import but
// where a setting here asks for it.
var completeOptions = []string{
	``,
	``,
	`,"deepCompletion":false`,
	`,"matcher":"CaseSensitive"`,
	`,"matcher":"CaseInsensitive"`,
	`,"usePlaceholders":true`,
	`,"completionDocumentation":false`,
	`,"completeFunctionCalls":false`,
	`,"experimentalPostfixCompletions":false`,
	`,"hoverKind":"FullDocumentation"`,
	`,"hoverKind":"NoDocumentation"`,
	`,"completeUnimported":true`,
	`,"completeUnimported":true`,
}

// completeTyped are texts an editor may type at the place it asks to
// complete: the start of names, selectors and the starts of
// expressions and statements.
var completeTyped = []string{
	"", "", "", "t.", "lib.", "two.", "x", "N", "s", "su", "t.N", "e.", "msg.", "T{", "&", "*", "(", " = ",
	"lib.N", "unsafe.", "t.Method(", "sum(", "fn(", "p", "c", "in", "_ = ", "var z = ", "return ", "go ", "defer ",
	"if ", "for ", "switch ", "case ", "[]", "map[string]", "func(", "make(", "len(", "ok", "Pi", "l", "fl", "v.",
}

// completeAt asks for completions of what the file name has at the
// place at, line:character, as an editor that the user asked.
func completeAt(id any, name, at string) step {
	return placeAsk("textDocument/completion", id, name, at, `,"context":{"triggerKind":1}`)
}

// completeTokens asks at every stride-th of the starts and ends of the
// tokens of text, the text of the file name, from the first-th on,
// numbered from id. A whole list of completions is long: asked at
// every token, the seeds would not fit in files of under 1 MB. It
// leaves out the lines of the imports, where gopls completes import
// paths with the go command's help, which rgopls does not build yet.
func completeTokens(id int, name, text string, stride, first int) []step {
	from, to := importLines(text)
	var places []string
	tokenAsks(id, text, true, func(_ int, at string) step {
		line, _, _ := strings.Cut(at, ":")
		if n, err := strconv.Atoi(line); err != nil || n < from || n > to {
			places = append(places, at)
		}
		return step{}
	})
	var steps []step
	for i := first; i < len(places); i += stride {
		steps = append(steps, completeAt(id+len(steps), name, places[i]))
	}
	return steps
}

// importLines are the first and last lines of the imports of text,
// counted from 0, or -1 and -2 where it has none.
func importLines(text string) (int, int) {
	fset := token.NewFileSet()
	file, err := parser.ParseFile(fset, "d.go", text, parser.ImportsOnly)
	if err != nil {
		panic(err)
	}
	from, to := -1, -2
	for _, decl := range file.Decls {
		if from < 0 {
			from = fset.Position(decl.Pos()).Line - 1
		}
		to = fset.Position(decl.End()).Line - 1
	}
	return from, to
}

// completedWith is a session in the folder defs whose editor has the
// capabilities caps and the extra settings options.
func completedWith(caps, options string, steps ...step) []step {
	session := viewed([]string{"defs"}, `"diagnosticsDelay":"1h","completionBudget":"0s","completeUnimported":false`+options, caps, steps...)
	session[0] = tool(typedLists(defsAll))
	return session
}

// completedSeeds ask for completions at the tokens of the file d.go
// of the folder defs, in the editor of completeCaps[i], at its share
// of them. The seeds of editor 0 also ask in every editor with other
// settings at the names of a file that names an import by its own
// name. Each editor's seeds fill a file of their own.
func completedSeeds(i int) [][]step {
	stop := call("s", "shutdown")
	const d, e = "defs/d.go", "defs/e.go"
	seeds := [][]step{completedWith(completeCaps[i], "", append(completeTokens(1, d, defsD, 12, 2*i), stop)...)}
	if i > 0 {
		return seeds
	}
	for j, caps := range completeCaps {
		seeds = append(seeds, completedWith(caps, completeOptions[2+j], opened(1, e, "go", 1, defsPlain),
			completeAt(2, e, "4:13"), completeAt(3, e, "4:14"), completeAt(4, e, "4:28"), stop))
	}
	return seeds
}

// completedText is text with typed inserted at a place in it chosen at
// random, and the place after the inserted text, as line:character.
func completedText(rng *rand.Rand, text string) (string, string) {
	at := rng.Intn(len(text) + 1)
	// Most places are the start or end of a word.
	for rng.Intn(3) > 0 && at > 0 && at < len(text) && isWordByte(text[at-1]) == isWordByte(text[at]) {
		at--
	}
	for at > 0 && at < len(text) && text[at] >= 0x80 && text[at] < 0xC0 {
		at--
	}
	typed := pick(rng, completeTyped)
	edited := text[:at] + typed + text[at:]
	place, err := protocol.NewMapper("file:///f/d.go", []byte(edited)).OffsetPosition(at + len(typed))
	if err != nil {
		panic(err)
	}
	return edited, fmt.Sprintf("%d:%d", place.Line, place.Character)
}

func isWordByte(b byte) bool {
	return b == '_' || b >= '0' && b <= '9' || b >= 'a' && b <= 'z' || b >= 'A' && b <= 'Z' || b >= 0x80
}

// completedSession is a session built at random in the folder defs: an
// editor of some kind with some settings opens and changes the files of
// the folder, types a little at a place and asks to complete there.
func completedSession(rng *rand.Rand) []step {
	steps := completedWith(pick(rng, completeCaps), pick(rng, completeOptions))
	names := []string{"defs/d.go", "defs/d.go", "defs/e.go", "defs/e.go", "defs/lib/l.go"}
	texts := map[string][]string{
		"defs/d.go":     {defsD, defsD, defsWide},
		"defs/e.go":     {defsE, defsPlain, defsHover, defsWide},
		"defs/lib/l.go": {defsLib},
	}
	version := map[string]int{}
	id := 10
	for n := 1 + rng.Intn(4); n > 0; n-- {
		id += 10
		name := pick(rng, names)
		text, at := completedText(rng, typedMutated(rng, pick(rng, texts[name]), rng.Intn(2)))
		if version[name] == 0 {
			version[name] = 1
			steps = append(steps, opened(id, name, "go", 1, text))
		} else {
			version[name]++
			steps = append(steps, edited(id, name, version[name], whole(text)))
		}
		steps = append(steps, completeAt(id+1, name, at))
		if rng.Intn(3) == 0 {
			line, char, _ := strings.Cut(at, ":")
			steps = append(steps, completeAt(id+2, name, fmt.Sprintf("%s:%d", line, max(0, atoi(char)-1-rng.Intn(3)))))
		}
	}
	if rng.Intn(3) > 0 {
		steps = append(steps, call("s", "shutdown"))
	}
	return steps
}

func atoi(s string) int {
	n := 0
	fmt.Sscan(s, &n)
	return n
}

// completedUnimportedSeeds ask for completions of packages the file
// does not import, by the start of their names, in files with no
// imports, one import and a block of imports, in an editor without
// and one with label details.
func completedUnimportedSeeds() [][]step {
	const e = "defs/e.go"
	words := []string{"fm", "str", "byt", "sor", "li", "syn", "net", "jso", "ut", "zzz"}
	body := "\nfunc unimp() {\n"
	for _, word := range words {
		body += "\t" + word + "\n"
	}
	body += "}\n"
	heads := []string{
		"package def\n",
		"package def\n\nimport \"example.com/defs/lib\"\n\nvar _ = lib.Other\n",
		"// Package def.\npackage def // def\n\nimport (\n\t\"os\"\n\n\t\"example.com/defs/lib\"\n)\n\nvar _, _ = os.Args, lib.Other\n",
	}
	var seeds [][]step
	for i, caps := range []string{completeCaps[0], completeCaps[3]} {
		steps := []step{}
		id := 1
		for j, head := range heads {
			text := head + body
			if j == 0 {
				steps = append(steps, opened(id, e, "go", 1, text))
			} else {
				steps = append(steps, edited(id, e, j+1, whole(text)))
			}
			id++
			first := strings.Count(head, "\n") + 2
			for k, word := range words {
				if (k+i+j)%2 == 0 {
					steps = append(steps, completeAt(id, e, fmt.Sprintf("%d:%d", first+k, 1+len(word))))
					id++
				}
			}
		}
		seeds = append(seeds, completedWith(caps, `,"completeUnimported":true`, append(steps, call("s", "shutdown"))...))
	}
	return seeds
}

// completedMembersSeeds ask for completions of members of packages the
// file does not import, after their names and a dot: of the standard
// library, of a package of the view that another file of the package
// imports, of one it imports by another name, and of none, in files
// with no imports, with a block of imports and with a build constraint
// of Go 1.22, in an editor with label details and one with snippets
// and placeholders too.
func completedMembersSeeds() [][]step {
	const e = "defs/e.go"
	words := []string{"fmt.Pr", "strings.TL", "rand.In", "lib.O", "two.", "json.U", "time.N",
		"slices.So", "zz.Fo", "sort.", "http.Hand", "sync.", "strings.ToLower", "lib.", "bytes.Buf",
		"slices.Rep", "strings.Lin"}
	// Each in a block of its own: a dot at the end of a line would
	// select the name on the next.
	body := "\nfunc members() {\n"
	for _, word := range words {
		body += "\t{ " + word + " }\n"
	}
	body += "}\n"
	heads := []string{
		"package def\n",
		"// Package def.\npackage def // def\n\nimport (\n\t\"os\"\n)\n\nvar _ = os.Args\n",
		"//go:build go1.22\n\npackage def\n",
	}
	settings := []string{``, `,"usePlaceholders":true`}
	var seeds [][]step
	for i, caps := range []string{completeCaps[3], completeCaps[4]} {
		steps := []step{}
		id := 1
		for j, head := range heads {
			text := head + body
			if j == 0 {
				steps = append(steps, opened(id, e, "go", 1, text))
			} else {
				steps = append(steps, edited(id, e, j+1, whole(text)))
			}
			id++
			first := strings.Count(head, "\n") + 2
			for k, word := range words {
				at := 3 + len(word)
				if word == "strings.ToLower" {
					at = 3 + len("strings.To")
				}
				steps = append(steps, completeAt(id, e, fmt.Sprintf("%d:%d", first+k, at)))
				id++
			}
		}
		options := `,"completeUnimported":true` + settings[i]
		seeds = append(seeds, completedWith(caps, options, append(steps, call("s", "shutdown"))...))
	}
	return seeds
}
