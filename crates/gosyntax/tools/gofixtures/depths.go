package main

import (
	"fmt"
	"go/parser"
	"go/token"
	"io"
	"sort"
	"strconv"
	"strings"
)

// A depthRow is a source that nests as deep as one likes: the part of
// format inside «» is repeated. A second pair inside the first is where
// the repetition stops, so that «(«1»)» gives (((1))).
type depthRow struct{ name, format string }

// depthRows are the rows of parseDepthTests in go/parser's
// parser_test.go, and after them rows that nest through the longest
// chains of calls in the Rust parser.
var depthRows = []depthRow{
	{"array", "package main; var x «[1]»int"},
	{"slice", "package main; var x «[]»int"},
	{"struct", "package main; var x «struct { X «int» }»"},
	{"pointer", "package main; var x «*»int"},
	{"func", "package main; var x «func()»int"},
	{"chan", "package main; var x «chan »int"},
	{"chan2", "package main; var x «<-chan »int"},
	{"interface", "package main; var x «interface { M() «int» }»"},
	{"map", "package main; var x «map[int]»int"},
	{"slicelit", "package main; var x = []any{«[]any{«»}»}"},
	{"arraylit", "package main; var x = «[1]any{«nil»}»"},
	{"structlit", "package main; var x = «struct{x any}{«nil»}»"},
	{"maplit", "package main; var x = «map[int]any{1:«nil»}»"},
	{"element", "package main; var x = struct{x any}{x: «{«»}»}"},
	{"dot", "package main; var x = «x.»x"},
	{"index", "package main; var x = x«[1]»"},
	{"slice", "package main; var x = x«[1:2]»"},
	{"slice3", "package main; var x = x«[1:2:3]»"},
	{"dottype", "package main; var x = x«.(any)»"},
	{"callseq", "package main; var x = x«()»"},
	{"methseq", "package main; var x = x«.m()»"},
	{"binary", "package main; var x = «1+»1"},
	{"binaryparen", "package main; var x = «1+(«1»)»"},
	{"unary", "package main; var x = «^»1"},
	{"addr", "package main; var x = «& »x"},
	{"star", "package main; var x = «*»x"},
	{"recv", "package main; var x = «<-»x"},
	{"call", "package main; var x = «f(«1»)»"},
	{"conv", "package main; var x = «(*T)(«1»)»"},
	{"label", "package main; func main() { «Label:» }"},
	{"if", "package main; func main() { «if true { «» }»}"},
	{"ifelse", "package main; func main() { «if true {} else » {} }"},
	{"switch", "package main; func main() { «switch { default: «» }»}"},
	{"typeswitch", "package main; func main() { «switch x.(type) { default: «» }» }"},
	{"for0", "package main; func main() { «for { «» }» }"},
	{"for1", "package main; func main() { «for x { «» }» }"},
	{"for3", "package main; func main() { «for f(); g(); h() { «» }» }"},
	{"forrange0", "package main; func main() { «for range x { «» }» }"},
	{"forrange1", "package main; func main() { «for x = range z { «» }» }"},
	{"forrange2", "package main; func main() { «for x, y = range z { «» }» }"},
	{"go", "package main; func main() { «go func() { «» }()» }"},
	{"defer", "package main; func main() { «defer func() { «» }()» }"},
	{"select", "package main; func main() { «select { default: «» }» }"},
	{"block", "package main; func main() { «{«»}» }"},

	{"funclit", "package main; var x = «func() { _ = «1» }»"},
	{"arraylen", "package main; var x «[len(«1»)]int»"},
	{"method", "package main; var x «interface { M(a ...«int») }»"},
	{"results", "package main; var x «interface { M(a «int») (b int) }»"},
	{"typearg", "package main; var x «G[«int»]»"},
}

func split(format string) (pre, mid, post string, ok bool) {
	start, end := strings.Index(format, "«"), strings.LastIndex(format, "»")
	if start < 0 || end < 0 {
		return format, "", "", false
	}
	return format[:start], format[start+len("«") : end], format[end+len("»"):], true
}

// expand is the source of format with its repeated part written count
// times.
func expand(format string, count int) string {
	pre, mid, post, _ := split(format)
	if left, base, right, ok := split(mid); ok {
		mid = strings.Repeat(left, count) + base + strings.Repeat(right, count)
	} else {
		mid = strings.Repeat(mid, count)
	}
	return pre + mid + post
}

func tooDeep(format string, count int) bool {
	_, err := parser.ParseFile(token.NewFileSet(), "", expand(format, count), parser.ParseComments|parser.SkipObjectResolution)
	return err != nil && strings.HasSuffix(err.Error(), "exceeded max nesting depth")
}

// writeDepths prints each row with the smallest number of repetitions at
// which go/parser reports that the source nests too deep.
func writeDepths(out io.Writer) {
	for _, row := range depthRows {
		least := sort.Search(200_000, func(count int) bool { return tooDeep(row.format, count) })
		fmt.Fprintf(out, "%s\t%s\t%d\n", row.name, strconv.Quote(row.format), least)
	}
}
