package main

import (
	"fmt"
	"math/rand"
	"regexp"
	"sort"
	"strconv"
	"strings"
)

// highlightAt asks for the highlights of the file name at the place
// at, line:character. With a selection, startLine:startCharacter-
// endLine:endCharacter, the request has gopls's range beside the
// position.
func highlightAt(id any, name, at string, selection ...string) step {
	place := func(at string) string {
		line, character, _ := strings.Cut(at, ":")
		return `{"line":` + line + `,"character":` + character + `}`
	}
	more := ""
	if len(selection) > 0 {
		start, end, _ := strings.Cut(selection[0], "-")
		more = `,"range":{"start":` + place(start) + `,"end":` + place(end) + `}`
	}
	return call(id, "textDocument/documentHighlight", `{"textDocument":{"uri":"`+uriOf(name)+`"},"position":`+place(at)+more+`}`)
}

// highlightItem finds the numbers of the range of one highlight in
// the JSON text of an answer.
var highlightItem = regexp.MustCompile(`^\{"start":\{"line":(\d+),"character":(\d+)\},"end":\{"line":(\d+),"character":(\d+)\}\},"kind":\d\}?$`)

// sortedHighlights is body with its highlights in the order of the
// text, if it is an answer with some: gopls lists them in the order
// of a map. The list is split in the JSON text, and an answer of
// another shape stays as it is.
func sortedHighlights(body string) string {
	const open, between, end = `"result":[{"range":`, `},{"range":`, `]`
	at := strings.Index(body, open)
	last := strings.LastIndex(body, end)
	if at < 0 || last < at {
		return body
	}
	items := strings.Split(body[at+len(open):last], between)
	keys := make(map[string][4]int, len(items))
	for i, item := range items {
		if i < len(items)-1 {
			item += "}"
		}
		items[i] = item
		numbers := highlightItem.FindStringSubmatch(item)
		if numbers == nil {
			return body
		}
		var key [4]int
		for k := range key {
			key[k], _ = strconv.Atoi(numbers[k+1])
		}
		keys[item] = key
	}
	sort.SliceStable(items, func(i, j int) bool {
		a, b := keys[items[i]], keys[items[j]]
		for k := range a {
			if a[k] != b[k] {
				return a[k] < b[k]
			}
		}
		return false
	})
	return body[:at] + `"result":[{"range":` + strings.Join(items, `,{"range":`) + body[last:]
}

// highlitText is a seed file of the highlight rules as a file of the
// package typed.
func highlitText(seed int) string {
	return strings.Replace(highlightSeeds[seed], "package p\n", "package typed\n", 1)
}

// highlitAsks are requests for the highlights of the file name with
// the text text at n places an editor may ask about, numbered from id.
func highlitAsks(rng *rand.Rand, id int, name, text string, n int) []step {
	var steps []step
	for i, at := range highlightSelections(rng, text, n) {
		start := fmt.Sprintf("%d:%d", at.Start.Line, at.Start.Character)
		if at.Start == at.End {
			steps = append(steps, highlightAt(id+i, name, start))
		} else {
			steps = append(steps, highlightAt(id+i, name, start, spanned(at)))
		}
	}
	return steps
}

// highlitSeeds are sessions in which an editor asks for highlights:
// in every state of the session, of files on disk and open, of each
// kind of thing gopls highlights, with and without a range, at places
// outside the file, of files of other kinds and files without a
// package, in a package made for a test and in the one of the tests
// outside a package, in broken files, and right after a change. Assembly and template files are left out: their
// highlights are not built.
func highlitSeeds() [][]step {
	stop := call("s", "shutdown")
	plain := `"capabilities":{}`
	soon := `"diagnosticsDelay":"20ms"`
	never := `"diagnosticsDelay":"1h"`
	all := typedLists(typedAll)
	const a, b, u = "typed/a.go", "typed/b.go", "typed/use/u.go"
	rng := rand.New(rand.NewSource(21))
	seeds := [][]step{
		// Without a view there is nothing to ask, in every state.
		{highlightAt("a", a, "2:5"), initialize, highlightAt("b", a, "2:5"), initialized, highlightAt("c", a, "2:5"),
			opened(3, a, "go", 1, typedA), highlightAt("d", a, "2:5"), shutdown, highlightAt("e", a, "2:5")},
		// Files on disk: a name, a name without an object, a type, a
		// package name and its import, and after the shutdown.
		typedWith(all, soon, plain, highlightAt(1, a, "2:5"), highlightAt(2, a, "4:8"), highlightAt(3, b, "3:5"),
			highlightAt(4, u, "5:27"), highlightAt(5, u, "2:10"), highlightAt(6, u, "5:31"), highlightAt(7, "typed/sub/s.go", "3:16"),
			stop, highlightAt(8, a, "2:5")),
		// The range: all zero, around the position, the position at
		// its ends, outside it, and a range that ends before it starts.
		typedWith(all, soon, plain, opened(1, a, "go", 1, typedFine),
			highlightAt(2, a, "3:5", "0:0-0:0"), highlightAt(3, a, "3:5", "3:5-3:6"), highlightAt(4, a, "3:5", "3:5-3:5"),
			highlightAt(5, a, "3:6", "3:5-3:6"), highlightAt(6, a, "3:7", "3:5-3:6"), highlightAt(7, a, "3:4", "3:5-3:6"),
			highlightAt(8, a, "3:5", "3:6-3:5"), highlightAt(9, a, "0:0", "3:5-3:6"), highlightAt(10, a, "3:5", "3:0-4:0"),
			highlightAt(11, a, "3:5", "3:5-40:0"), highlightAt(12, a, "0:0", "0:0-0:1"), highlightAt(13, a, "3:20", "3:15-3:27"),
			call(14, "textDocument/documentHighlight", `{"textDocument":{"uri":"`+uriOf(a)+`"}}`),
			call(15, "textDocument/documentHighlight", `{"textDocument":{"uri":"`+uriOf(a)+`"},"position":{"line":3,"character":5},"range":null}`),
			highlightAt(16, a, "3:7", "3:5-3:5"), highlightAt(17, a, "3:5", "3:6-3:6"), stop),
		// Places that are not in the file.
		typedWith(all, soon, plain, highlightAt(1, a, "40:0"), highlightAt(2, a, "2:200"), highlightAt(3, a, "6:0"),
			highlightAt(4, a, "7:0"), highlightAt(5, a, "2:5", "2:5-2:200"), stop),
		// Files of other kinds, files that are not there, and files
		// no package has: on disk, open, and asked about twice.
		typedWith(all, soon, plain, highlightAt(1, "typed/go.mod", "0:0"), highlightAt(2, "typed/f.txt", "0:0"),
			highlightAt(3, "typed", "0:0"), highlightAt(4, "typed/none.go", "0:0"), highlightAt(5, "typed/none.go", "0:0"),
			highlightAt(6, "typed/in/in.go", "3:6"), opened(7, "typed/o.go", "go", 1, typedFine), highlightAt(8, "typed/o.go", "3:5"),
			highlightAt(9, "typed/o.go", "3:5"), highlightAt(10, "b.go", "0:0"), stop),
		// What the editor calls an open file counts before its name.
		typedWith(all, soon, plain, opened(1, a, "plaintext", 1, typedFine), highlightAt(2, a, "3:5"),
			opened(3, "typed/f.txt", "go", 1, typedFine), highlightAt(4, "typed/f.txt", "3:5"),
			opened(5, b, "go.mod", 1, typedB), highlightAt(6, b, "3:5"), stop),
		// A package made for a test beside the package itself.
		typedWith(typedLists(typedTested()), soon, plain, opened(1, "typed/a_test.go", "go", 1, typedTest),
			highlightAt(2, "typed/a_test.go", "2:27"), opened(3, a, "go", 1, typedA), highlightAt(4, a, "2:5"),
			highlightAt(5, "typed/a_test.go", "2:5"), highlightAt(6, b, "6:5"),
			// A name of the test file is no name in the package
			// itself, which is the one asked about a file of both.
			edited(7, "typed/a_test.go", 2, whole("package typed\n\nvar onlyInTest = 1\n")),
			edited(8, a, 2, whole("package typed\n\nvar A = onlyInTest\n\nfunc F() int { return onlyInTest }\n")),
			highlightAt(9, a, "2:10"), highlightAt(10, "typed/a_test.go", "2:6"), stop),
		// The package of the tests outside the package is no package
		// made for the test of another.
		typedWith(typedLists(typedRoot+typedOuter()), soon, plain,
			opened(1, "typed/a_test.go", "go", 1, "package typed_test\n\nvar X = 1\n\nvar Y = X\n"),
			highlightAt(2, "typed/a_test.go", "2:4"), stop),
		// Files that do not parse, and the other file of the package.
		typedWith(all, soon, plain, opened(1, "typed/syn/x.go", "go", 1, typedSynX), highlightAt(2, "typed/syn/x.go", "6:4"),
			highlightAt(3, "typed/syn/x.go", "3:6"), highlightAt(4, "typed/syn/y.go", "4:8"),
			edited(5, "typed/syn/x.go", 2, whole("package syn\n\nvar A = 1 +\n")), highlightAt(6, "typed/syn/x.go", "2:4"),
			highlightAt(7, "typed/syn/y.go", "4:8"), highlightAt(8, "typed/syn/y.go", "2:4"), stop),
		// Right after a change, when nothing else has checked the
		// package, and after the file is closed again.
		typedWith(all, never, plain, opened(1, a, "go", 1, typedA), highlightAt(2, a, "2:5"),
			edited(3, a, 2, whole(typedFine)), highlightAt(4, a, "3:22"), edited(5, a, 3, whole(typedKinds)),
			highlightAt(6, a, "26:5"), highlightAt(7, a, "4:4"), highlightAt(8, a, "29:3"), shut(9, a), highlightAt(10, a, "2:5"), stop),
		typedWith(all, soon+`,"diagnosticsTrigger":"Save"`, plain, opened(1, a, "go", 1, typedA), edited(2, a, 2, whole(typedFine)),
			highlightAt(3, a, "3:22"), saved(4, a), highlightAt(5, a, "3:5"), stop),
		// A file with another name than its package, and a change in
		// an imported package.
		typedWith(all, soon, plain, opened(1, b, "go", 1, "package other\n\nfunc Helper() int { return 1 }\n"),
			highlightAt(2, b, "2:5"), opened(3, a, "go", 1, typedFine), highlightAt(4, a, "3:22"), highlightAt(5, b, "2:5"),
			opened(6, u, "go", 1, typedUse), highlightAt(7, u, "5:27"), opened(8, "typed/sub/s.go", "go", 1, typedSub),
			edited(9, "typed/sub/s.go", 2, whole("package sub\n\nfunc Twice(s string) string { return s + s }\n\nvar Name = 2\n")),
			highlightAt(10, u, "5:27"), highlightAt(11, u, "5:36"), highlightAt(12, "typed/sub/s.go", "2:11"), stop),
		// Text outside ASCII, in UTF-16.
		typedWith(all, soon, plain, opened(1, a, "go", 1, typedWide), highlightAt(2, a, "2:4"), highlightAt(3, a, "2:7"),
			highlightAt(4, a, "4:16"), highlightAt(5, a, "4:38"), highlightAt(6, a, "4:59"), highlightAt(7, a, "4:61"), stop),
	}
	// Each kind of thing gopls highlights, at places an editor may
	// ask about. The whole diagnosis is put off, because gopls's
	// analyzers have something to say of these files.
	for seed := range highlightSeeds {
		text := highlitText(seed)
		steps := []step{opened(1, a, "go", 1, text)}
		steps = append(steps, highlitAsks(rng, 2, a, text, 14)...)
		seeds = append(seeds, typedWith(all, never, plain, append(steps, stop)...))
	}
	return seeds
}

// highlitSession is a session built at random in the folder typed:
// an editor opens, changes and closes the files of packages that the
// go command lists, and asks for highlights between.
func highlitSession(rng *rand.Rand) []step {
	s := typedLists(typedAll)
	if rng.Intn(4) == 0 {
		s = typedLists(typedTested())
	}
	options := `"diagnosticsDelay":"` + pick(rng, []string{"0s", "20ms", "1h", "1h", "1h"}) + `"`
	steps := typedWith(s, options, `"capabilities":{}`)
	names := []string{"typed/a.go", "typed/a.go", "typed/b.go", "typed/sub/s.go", "typed/use/u.go", "typed/syn/y.go", "typed/a_test.go", "typed/o.go"}
	onDisk := map[string]string{"typed/a.go": typedA, "typed/b.go": typedB, "typed/sub/s.go": typedSub, "typed/use/u.go": typedUse, "typed/syn/y.go": typedSynY, "typed/a_test.go": typedTest}
	text := func(name string) string {
		switch name {
		case "typed/sub/s.go", "typed/use/u.go", "typed/syn/y.go":
			return typedMutated(rng, onDisk[name], rng.Intn(4))
		}
		if rng.Intn(2) == 0 {
			return typedMutated(rng, highlitText(rng.Intn(len(highlightSeeds))), rng.Intn(4))
		}
		return typedMutated(rng, pick(rng, typedTexts), rng.Intn(5))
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
			steps = append(steps, highlitAsks(rng, id, name, has, 1+rng.Intn(3))...)
		case version[name] == 0 || roll < 6:
			version[name], now[name] = 1, text(name)
			steps = append(steps, opened(id, name, "go", 1, now[name]))
		case roll < 9:
			version[name]++
			now[name] = text(name)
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
