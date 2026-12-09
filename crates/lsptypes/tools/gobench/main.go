// Command gobench times Go's json.Unmarshal into gopls's parameter types
// on the cases of examples/bench.rs and prints the same lines, through
// the Go twin of the stopwatch crate.
//
//	(cd crates/lsptypes/tools/gobench && GOTOOLCHAIN=go1.27.0 GOFLAGS=-mod=mod go run .)
//
// A decode case is protocol.UnmarshalJSON, which is what gopls calls for
// the parameters of every request. A retained case is the bytes of heap
// that the decoded value holds. The case listed is the json.Decoder of
// go/packages over examples/listed.json, 200 times one after the other.
//
// With -initialize it writes examples/initialize.json instead: the
// parameters of an initialize request with every client capability of
// the protocol set, which is about what a full editor sends.
package main

import (
	"bytes"
	"encoding/json"
	"flag"
	"fmt"
	"os"
	"reflect"
	"runtime"
	"strings"

	"golang.org/x/tools/gopls/internal/protocol"
	"golang.org/x/tools/internal/gocommand"
	"golang.org/x/tools/internal/packagesinternal"
	"rgopls.local/stopwatch"
)

// hover is the parameters of the same name in examples/bench.rs.
const hover = `{"textDocument":{"uri":"file:///w/a.go"},"position":{"line":2,"character":5}}`

// change is the parameters of the same name in examples/bench.rs.
func change() string {
	quoted, err := json.Marshal(stopwatch.GoFile(1500))
	if err != nil {
		panic(err)
	}
	return `{"textDocument":{"uri":"file:///w/a.go","version":7},"contentChanges":[{"text":` + string(quoted) + "}]}"
}

// item is the parameters of the same name in examples/bench.rs.
const item = `{"label":"Name7","kind":3,"detail":"func(x int) string","sortText":"00007","filterText":"Name7","insertTextFormat":2,"textEdit":{"range":{"start":{"line":10,"character":4},"end":{"line":10,"character":8}},"newText":"Name7(${1:x})"},"data":{"uri":"file:///w/a.go","index":7}}`

// actions is the parameters of the same name in examples/bench.rs.
func actions() string {
	var text strings.Builder
	text.WriteString(`{"textDocument":{"uri":"file:///w/a.go"},"range":{"start":{"line":10,"character":0},"end":{"line":30,"character":0}},"context":{"only":["quickfix","source.organizeImports"],"triggerKind":1,"diagnostics":[`)
	for index := range 20 {
		if index > 0 {
			text.WriteByte(',')
		}
		fmt.Fprintf(&text, `{"range":{"start":{"line":%d,"character":4},"end":{"line":%d,"character":9}},"severity":1,"code":"UndeclaredName","codeDescription":{"href":"https://pkg.go.dev/golang.org/x/tools/internal/typesinternal#UndeclaredName"},"source":"compiler","message":"undefined: name%d"}`, 10+index, 10+index, index)
	}
	text.WriteString("]}}")
	return text.String()
}

// fill sets every field under v that JSON can show: each pointer points
// to a value, each slice and map has one element, and each scalar is
// not zero. A value of any type stays nil, and so does a union, which
// is a struct around one.
func fill(v reflect.Value, depth int) {
	switch v.Kind() {
	case reflect.Bool:
		v.SetBool(true)
	case reflect.String:
		if v.Type() == reflect.TypeFor[protocol.DocumentURI]() {
			v.SetString("file:///w")
		} else {
			v.SetString("markdown")
		}
	case reflect.Int32:
		v.SetInt(1)
	case reflect.Uint32:
		v.SetUint(1)
	case reflect.Float64:
		v.SetFloat(1.5)
	case reflect.Pointer:
		if depth < 12 {
			v.Set(reflect.New(v.Type().Elem()))
			fill(v.Elem(), depth+1)
		}
	case reflect.Slice:
		if v.Type() == reflect.TypeFor[json.RawMessage]() {
			v.SetBytes([]byte(`{"usePlaceholders":true}`))
		} else if depth < 12 {
			v.Set(reflect.MakeSlice(v.Type(), 1, 1))
			fill(v.Index(0), depth+1)
		}
	case reflect.Map:
		elem := reflect.New(v.Type().Elem()).Elem()
		fill(elem, depth+1)
		key := reflect.New(v.Type().Key()).Elem()
		fill(key, depth+1)
		v.Set(reflect.MakeMap(v.Type()))
		v.SetMapIndex(key, elem)
	case reflect.Struct:
		for i := range v.NumField() {
			fill(v.Field(i), depth+1)
		}
	}
}

// initialize is the text of examples/initialize.json.
func initialize() []byte {
	var params protocol.ParamInitialize
	fill(reflect.ValueOf(&params).Elem(), 0)
	text, err := json.Marshal(&params)
	if err != nil {
		panic(err)
	}
	return append(text, '\n')
}

// copies is how many decoded values a retained case holds.
const copies = 256

// heap is the bytes of heap in use after a collection.
func heap() uint64 {
	var stats runtime.MemStats
	runtime.GC()
	runtime.ReadMemStats(&stats)
	return stats.HeapAlloc
}

// measure times decoding text into a new value of fresh, and weighs
// what the value holds.
func measure(name, text string, fresh func() any) {
	params := []byte(text)
	stopwatch.Report("decode/"+name, func() int {
		if err := protocol.UnmarshalJSON(params, fresh()); err != nil {
			return 0
		}
		return len(params)
	})
	// One value is too little to tell from what else the runtime
	// allocates, so many are held and the mean is taken.
	held := make([]any, copies)
	before := heap()
	for index := range held {
		held[index] = fresh()
		if err := protocol.UnmarshalJSON(params, held[index]); err != nil {
			panic(err)
		}
	}
	bytes := (heap() - before) / copies
	fmt.Printf("retained/%s\t%d\t%d\t%d\t%d\n", name, bytes, bytes, bytes, len(params))
	runtime.KeepAlive(held)
	// The text must outlive the last measurement, or the collector
	// takes it and its bytes are subtracted from what the values hold.
	runtime.KeepAlive(params)
}

// A listed is one package of `go list -json`, with the fields of the
// type go/packages decodes it into.
type listed struct {
	ImportPath, Dir, Name, Target, Export, ForTest       string
	GoFiles, CompiledGoFiles, IgnoredGoFiles             []string
	IgnoredOtherFiles, EmbedPatterns, EmbedFiles, CFiles []string
	CgoFiles, CXXFiles, MFiles, HFiles, FFiles, SFiles   []string
	SwigFiles, SwigCXXFiles, SysoFiles, Imports, Deps    []string
	TestGoFiles, TestImports, XTestGoFiles, XTestImports []string
	ImportMap                                            map[string]string
	Module                                               *gocommand.ModuleJSON
	DepOnly                                              bool
	Error                                                *packagesinternal.PackageError
	DepsErrors                                           []*packagesinternal.PackageError
}

// all decodes the packages of text as go/packages does.
func all(text []byte) []*listed {
	var packages []*listed
	for dec := json.NewDecoder(bytes.NewReader(text)); dec.More(); {
		p := new(listed)
		if err := dec.Decode(p); err != nil {
			panic(err)
		}
		packages = append(packages, p)
	}
	return packages
}

// measureStream times decoding text, packages that `go list` printed
// one after the other, and weighs what the decoded packages hold.
func measureStream(name string, text []byte) {
	stopwatch.Report("decode/"+name, func() int {
		all(text)
		return len(text)
	})
	const copies = 8
	held := make([][]*listed, copies)
	before := heap()
	for index := range held {
		held[index] = all(text)
	}
	bytes := (heap() - before) / copies
	fmt.Printf("retained/%s\t%d\t%d\t%d\t%d\n", name, bytes, bytes, bytes, len(text))
	runtime.KeepAlive(held)
	runtime.KeepAlive(text)
}

func main() {
	write := flag.Bool("initialize", false, "write the parameters of a full initialize request")
	flag.Parse()
	if *write {
		os.Stdout.Write(initialize())
		return
	}
	full, err := os.ReadFile("../../examples/initialize.json")
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	measure("hover", hover, func() any { return new(protocol.HoverParams) })
	measure("item", item, func() any { return new(protocol.CompletionItem) })
	measure("actions", actions(), func() any { return new(protocol.CodeActionParams) })
	measure("initialize", strings.TrimSpace(string(full)), func() any { return new(protocol.ParamInitialize) })
	measure("change", change(), func() any { return new(protocol.DidChangeTextDocumentParams) })
	one, err := os.ReadFile("../../examples/listed.json")
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	measureStream("listed", bytes.Repeat(one, 200))
}
