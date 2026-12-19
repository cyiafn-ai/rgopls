package main

import (
	"encoding/json"
	"fmt"
	"math/rand"
	"sort"
	"strings"
	"unicode"
)

// soughtText is a file of the package of defs with a symbol of every
// kind gopls's workspace symbols tell: methods of generic and pointer
// receivers, structs inside structs, embedded fields of every shape,
// interfaces that embed others, exported and unexported names at
// every depth and names that are not ASCII.
const soughtText = `package def

import l2 "example.com/defs/lib"

type Outer struct {
	Inner struct {
		Deep struct {
			Deeper struct{ Deepest int }
		}
		shallow, Twin int
	}
	l2.Named
	*Gen[int, string]
	Face
	(Fn)
	[]int
	privé  struct{ Ünïcode bool }
}

type Gen[P any, Q comparable] struct{ f P; g Q }

type Face interface {
	Do(x int) (y bool)
	l2.Faced
	interface{ Hidden() }
	Inline() interface{ Nested() }
}

type Fn func()

type (
	Alias = Outer
	Named Outer
)

func (o *Outer) Method() {}
func (Gen[P, Q]) Generic() {}
func ((Named)) paren() {}
func (**Outer) twice() {}
func (o Outer[T]) bad() {}

const MaxValue, minValue = 1, 2

var DefaultName, _ = "x", 1

func Fuzzy_Match_Me() {}
func fuzzymatchme() {}
func FMM() {}
func ÉtéFunc() {}
`

// soughtQueries are the queries the seeds ask: names whole and in
// part, in every case, with gopls's ^, ' and $ forms, several fields,
// package names and paths, and queries that match nothing.
var soughtQueries = []string{
	"Outer", "outer", "OUTER", "Out", "o", "O", "Deep", "deepest", "Outer.Inner.Deep", "Inner.Twin",
	"Method", "method", "Outer.Method", "Generic", "paren", "twice", "bad", "Named", "named", "Hello",
	"Face", "Face.Do", "Do", "Faced", "Hidden", "Inline", "Nested", "Fn", "MaxValue", "minvalue",
	"DefaultName", "_", "fmm", "FMM", "Fuzzy_Match_Me", "fuzzy match", "été", "ÉtéFunc", "ünïcode", "privé",
	"^Out", "^out", "^def.", "^example", "'Inner", "'inner", "'.Deep", "Me$", "me$", "Deepest$",
	"def.Outer", "def.", "lib.Named", "lib", "example.com/defs", "example.com/defs/lib.Named", "defs/lib", "l2",
	"Outer Method", "out meth", "^Out Method$", "'Gen 'Generic", "zzz", "Qqq", "x y z", " ", "\t", "$",
	"^", "'", "T", "t", "T.Method", "Count", "New", "Big", "Gen.f", "uses", "printf", "Al", "e", "E",
	"string", "int", "[]int", "Gen[int, string]", "builtin", "append", "unsafe", "Pointer", "Sizeof", "error",
}

// soughtAt asks for the workspace symbols that match query.
func soughtAt(id any, query string) step {
	return call(id, "workspace/symbol", `{"query":`+quote(query)+`}`)
}

// soughtOptions are the settings of workspace symbols the seeds go
// through.
func soughtOptions(matcher, style, scope string) string {
	return `"diagnosticsDelay":"1h","symbolMatcher":"` + matcher + `","symbolStyle":"` + style + `","symbolScope":"` + scope + `"`
}

// soughtFew are the queries asked with every matcher, style and
// scope.
var soughtFew = []string{"Outer", "out", "Deep", "Method", "outer.method", "lib.Named", "^Out", "'Inner", "me$", "fuzzy match", "été", "example.com/defs"}

// soughtSeeds are sessions in which an editor asks for workspace
// symbols, in five parts that each make a file under 1 MB: the few
// queries with each matcher, style and scope (parts 0 and 1), every
// query with the default settings (part 2), with the fuzzy matcher
// and with the tests of a package listed (part 3), and with other
// files open, directory filters, changed files, before the folder has
// a view and with two folders (part 4).
func soughtSeeds(part int) [][]step {
	const e = "defs/e.go"
	with := func(packages, options string) func(steps ...step) []step {
		return func(steps ...step) []step { return defsWith(packages, options, steps...) }
	}
	asks := func(queries []string) []step {
		var steps []step
		for i, query := range queries {
			steps = append(steps, soughtAt(10+i, query))
		}
		return steps
	}
	open := []step{opened(1, e, "go", 1, soughtText)}
	plain := soughtOptions("FastFuzzy", "Dynamic", "all")
	var seeds [][]step
	switch part {
	case 0, 1:
		matchers := [][]string{{"FastFuzzy", "Fuzzy"}, {"CaseSensitive", "CaseInsensitive"}}[part]
		for _, matcher := range matchers {
			for _, style := range []string{"Dynamic", "Full", "Package"} {
				for _, scope := range []string{"workspace", "all"} {
					seeds = append(seeds, inHundreds(with(defsAll, soughtOptions(matcher, style, scope)), open, asks(soughtFew))...)
				}
			}
		}
	case 2:
		seeds = append(seeds, inHundreds(with(defsAll, plain), open, asks(soughtQueries))...)
		workspace := soughtOptions("FastFuzzy", "Dynamic", "workspace")
		seeds = append(seeds, inHundreds(with(defsAll, workspace), open, asks(soughtQueries))...)
	case 3:
		fuzzy := soughtOptions("Fuzzy", "Dynamic", "all")
		seeds = append(seeds, inHundreds(with(defsAll, fuzzy), open, asks(soughtQueries))...)
		seeds = append(seeds, inHundreds(with(defsTested(), plain), open, asks(soughtQueries))...)
	default:
		seeds = append(seeds, inHundreds(with(defsAll, plain), []step{opened(1, e, "go", 1, tokenedText)}, asks(soughtQueries))...)
		seeds = append(seeds, inHundreds(with(defsAll, plain), []step{opened(1, e, "go", 1, tokenedBroken)}, asks(soughtQueries))...)
		for _, filters := range []string{`["-lib"]`, `["-"]`, `["-","+lib"]`, `["-**/lib"]`, `["-builtin","-unsafe"]`, `["-defs"]`} {
			options := plain + `,"directoryFilters":` + filters
			seeds = append(seeds, with(defsAll, options)(soughtAt(1, "e"), soughtAt(2, "Named"), soughtAt(3, "Pointer"), call("s", "shutdown")))
		}
		seeds = append(seeds, with(defsAll, plain)(
			soughtAt(1, ""), soughtAt(2, "Method"), open[0], soughtAt(3, "Method"),
			edited(4, e, 2, whole(strings.Replace(soughtText, "Method", "Renamed", 1))), soughtAt(5, "Method"), soughtAt(6, "Renamed"),
			shut(7, e), soughtAt(8, "Method"), call("s", "shutdown")))
		// A hundred functions that an exact query matches best, and
		// thirty fields that it matches less well: the answer holds the
		// hundred alone, which no tie at the cut makes random. The
		// functions come in an order that is not that of their names,
		// backwards or not.
		var hundred strings.Builder
		hundred.WriteString("package def\n\ntype Thirty struct {\n")
		for i := 0; i < 30; i++ {
			fmt.Fprintf(&hundred, "\tHundred%03d int\n", i)
		}
		hundred.WriteString("}\n\n")
		for i := 0; i < 100; i++ {
			fmt.Fprintf(&hundred, "func Hundred%03d() {}\n", i*37%100)
		}
		exact := soughtOptions("CaseSensitive", "Dynamic", "workspace")
		seeds = append(seeds, with(defsAll, exact)(opened(1, e, "go", 1, hundred.String()), soughtAt(2, "Hundred"), soughtAt(3, "Hundred0"), call("s", "shutdown")))
		// Names of the built-ins against unexported names of the
		// workspace, which count less outside it.
		builtins := []step{opened(1, e, "go", 1, "package def\n\nfunc capacity() {}\nfunc Lenient() {}\nfunc newsy() {}\nvar copyist, printer, maker int\nfunc appendix() {}\n")}
		for i, query := range []string{"cap", "len", "new", "copy", "print", "make", "append", "error", "Err", "any", "comp"} {
			builtins = append(builtins, soughtAt(2+i, query))
		}
		seeds = append(seeds, with(defsAll, plain)(append(builtins, call("s", "shutdown"))...))
		// Before initialize, and with two folders.
		seeds = append(seeds, []step{soughtAt(1, "x"), call("i", "initialize", `{"capabilities":{}}`), soughtAt(2, "x"), call("s", "shutdown")})
		two := viewed([]string{"defs", "defs/lib"}, plain, `"capabilities":{}`, soughtAt(1, "Named"), soughtAt(2, "l"), call("s", "shutdown"))
		two[0] = tool(typedLists(defsAll))
		seeds = append(seeds, two)
	}
	return seeds
}

// soughtQuery is a random query: a part of a name in text, maybe in
// another case, maybe with gopls's ^, ' or $, or a query of the list.
func soughtQuery(rng *rand.Rand, text string) string {
	if rng.Intn(3) == 0 {
		return pick(rng, soughtQueries)
	}
	words := strings.FieldsFunc(text, func(r rune) bool { return !unicode.IsLetter(r) && !unicode.IsDigit(r) && r != '_' && r != '.' })
	if len(words) == 0 {
		return "x"
	}
	word := []rune(pick(rng, words))
	start := rng.Intn(len(word))
	end := start + 1 + rng.Intn(len(word)-start)
	query := string(word[start:end])
	switch rng.Intn(8) {
	case 0:
		query = strings.ToLower(query)
	case 1:
		query = strings.ToUpper(query)
	case 2:
		query = "^" + query
	case 3:
		query = "'" + query
	case 4:
		query += "$"
	case 5:
		query += " " + soughtQuery(rng, text)
	}
	return query
}

// soughtAsks are n random workspace symbol requests numbered from id.
func soughtAsks(rng *rand.Rand, id int, text string, n int) []step {
	var steps []step
	for i := 0; i < n; i++ {
		steps = append(steps, soughtAt(id+i, soughtQuery(rng, text)))
	}
	return steps
}

// soughtMethod names the random sessions that ask for workspace
// symbols.
const soughtMethod = "workspace/symbol"

// soughtSettings are random settings of workspace symbols.
func soughtSettings(rng *rand.Rand) string {
	matcher := pick(rng, []string{"FastFuzzy", "FastFuzzy", "Fuzzy", "CaseSensitive", "CaseInsensitive"})
	style := pick(rng, []string{"Dynamic", "Dynamic", "Full", "Package"})
	scope := pick(rng, []string{"all", "workspace"})
	options := soughtOptions(matcher, style, scope)
	if rng.Intn(6) == 0 {
		options += fmt.Sprintf(`,"directoryFilters":["-%s"]`, pick(rng, []string{"lib", "builtin", "unsafe", "d"}))
	}
	return options
}

// steadySymbols is the answer body to a workspace/symbol request with
// each run of symbols of one name sorted by URI and place. gopls ranks
// symbols on goroutines and merges what they found in the order they
// end, so two symbols of the same name and score come in either order.
func steadySymbols(body string) string {
	var answer struct {
		Result []json.RawMessage `json:"result"`
	}
	if json.Unmarshal([]byte(body), &answer) != nil || len(answer.Result) < 2 {
		return body
	}
	var parts []string
	for _, raw := range answer.Result {
		parts = append(parts, string(raw))
	}
	whole := "[" + strings.Join(parts, ",") + "]"
	if !strings.Contains(body, whole) {
		return body
	}
	type key struct {
		Name     string `json:"name"`
		Location struct {
			URI   string `json:"uri"`
			Range struct {
				Start struct{ Line, Character int } `json:"start"`
			} `json:"range"`
		} `json:"location"`
	}
	keys := make([]key, len(parts))
	for i, raw := range answer.Result {
		if json.Unmarshal(raw, &keys[i]) != nil {
			return body
		}
	}
	order := make([]int, len(parts))
	for i := range order {
		order[i] = i
	}
	for start := 0; start < len(order); {
		end := start + 1
		for end < len(order) && keys[end].Name == keys[start].Name {
			end++
		}
		run := order[start:end]
		sort.SliceStable(run, func(i, j int) bool {
			a, b := keys[run[i]].Location, keys[run[j]].Location
			if a.URI != b.URI {
				return a.URI < b.URI
			}
			if a.Range.Start.Line != b.Range.Start.Line {
				return a.Range.Start.Line < b.Range.Start.Line
			}
			return a.Range.Start.Character < b.Range.Start.Character
		})
		start = end
	}
	sorted := make([]string, len(parts))
	for i, at := range order {
		sorted[i] = parts[at]
	}
	return strings.Replace(body, whole, "["+strings.Join(sorted, ",")+"]", 1)
}
