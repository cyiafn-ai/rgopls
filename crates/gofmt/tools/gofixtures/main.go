// Command gofixtures records what go/printer and go/format make of many
// Go sources, one tab-separated record per line, for the tests in
// src/tests to compare with.
//
//	cd crates/gofmt/tools/gofixtures
//	GOTOOLCHAIN=go1.27.0 go run . -seeds > ../../src/tests/seeds.tsv
//	GOTOOLCHAIN=go1.27.0 go run . > /tmp/gofmt.tsv
//	GOTOOLCHAIN=go1.27.0 go run . -std > /tmp/gofmt-std.tsv
//	GOFMT_FIXTURES=/tmp/gofmt.tsv cargo test --release -p gofmt fixtures
//
// The input of a record is a header, and then either a line feed and a
// source text, or " @" and the path of a file that holds the text. The
// header "source" asks for format.Source of the text. The header
// "print <mode> <tabwidth> <indent>" asks for what a printer.Config
// with these values prints for the file that the text parses to, syntax
// errors or not: the parser makes a tree of any text, and gopls prints
// such trees. The answer is the output, quoted by strconv.Quote because
// it need not be UTF-8 and the test answers with a string, or "error"
// where format.Source fails. For a text in a file, a long answer is "#", the
// 64-bit FNV-1a hash of the quoted output and its length. Input and
// answer are quoted by strconv.Quote.
//
// The seeds are the files of the tests of go/printer and go/format
// under third_party/go/src, which the paths of the seed records are
// relative to, the texts of those tests, the texts listed in seeds.go,
// the files of sweeps.go, the records of found.go,
// and then 500 texts that start from the declarations of the tests'
// files alone. Without -seeds the inputs are -n texts: declarations of
// the standard library and seeds after random edits, files of random
// import blocks. With -std they are all files of the
// standard library, by their paths.
package main

import (
	"bufio"
	"bytes"
	"flag"
	"fmt"
	"go/ast"
	"go/format"
	"go/parser"
	"go/printer"
	"go/token"
	"hash/fnv"
	"io/fs"
	"math/rand"
	"os"
	"path/filepath"
	"runtime"
	"sort"
	"strconv"
	"strings"
)

func check(err error) {
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}

// answer is what Go makes of the text src under the header.
func answer(header string, src []byte) (out []byte, ok bool) {
	fields := strings.Fields(header)
	if fields[0] == "source" {
		out, err := format.Source(src)
		return out, err == nil
	}
	var numbers [3]int
	for i := range numbers {
		n, err := strconv.Atoi(fields[1+i])
		check(err)
		numbers[i] = n
	}
	fset := token.NewFileSet()
	// A text with syntax errors has a tree too, and the printer prints it.
	file, _ := parser.ParseFile(fset, "", src, parser.ParseComments|parser.SkipObjectResolution)
	if file == nil {
		return nil, false
	}
	config := printer.Config{Mode: printer.Mode(numbers[0]), Tabwidth: numbers[1], Indent: numbers[2]}
	var buf bytes.Buffer
	if fields[0] == "types" {
		return fieldTypes(&config, fset, fset, file), true
	}
	if fields[0] == "bare" {
		return fieldTypes(&config, fset, token.NewFileSet(), file), true
	}
	if fields[0] == "decls" {
		return declsAlone(&config, fset, file), true
	}
	if fields[0] == "specs" {
		return typeSpecsAlone(&config, fset, file), true
	}
	if err := config.Fprint(&buf, fset, file); err != nil {
		return nil, false
	}
	return buf.Bytes(), true
}

// fieldTypes prints, each alone, the type of every field of the file:
// of structs, of interfaces, and of the receivers, type parameters,
// parameters and results of functions. It writes a line for each with
// where the type starts and ends and what Fprint writes for it, in the
// order of those places. A place past the end of the text is 0, as a
// file set has it. The types are printed with the file set shown, which
// is the one of the file or an empty one: gopls prints such a type with
// an empty one for the hover of a return statement.
func fieldTypes(config *printer.Config, fset, shown *token.FileSet, file *ast.File) []byte {
	type printed struct {
		pos, end int
		text     string
	}
	var all []printed
	ast.Inspect(file, func(node ast.Node) bool {
		field, ok := node.(*ast.Field)
		if !ok || field.Type == nil {
			return true
		}
		var buf bytes.Buffer
		text := "error"
		if err := config.Fprint(&buf, shown, field.Type); err == nil {
			text = strconv.Quote(buf.String())
		}
		pos, end := fset.Position(field.Type.Pos()).Offset, fset.Position(field.Type.End()).Offset
		all = append(all, printed{pos, end, text})
		return true
	})
	sort.SliceStable(all, func(i, j int) bool {
		if all[i].pos != all[j].pos {
			return all[i].pos < all[j].pos
		}
		return all[i].end < all[j].end
	})
	var out bytes.Buffer
	for _, one := range all {
		fmt.Fprintf(&out, "%d %d %s\n", one.pos, one.end, one.text)
	}
	return out.Bytes()
}

// declsAlone prints, each alone, every declaration of the file with
// its Doc set to nil, as gopls's hoverBuiltin prints the declaration of
// a built-in. It writes a line for each with where it starts and ends
// and what Fprint writes for it.
func declsAlone(config *printer.Config, fset *token.FileSet, file *ast.File) []byte {
	var out bytes.Buffer
	for _, decl := range file.Decls {
		switch d := decl.(type) {
		case *ast.GenDecl:
			copied := *d
			copied.Doc = nil
			decl = &copied
		case *ast.FuncDecl:
			copied := *d
			copied.Doc = nil
			decl = &copied
		}
		var buf bytes.Buffer
		text := "error"
		if err := config.Fprint(&buf, fset, decl); err == nil {
			text = strconv.Quote(buf.String())
		}
		pos, end := fset.Position(decl.Pos()).Offset, fset.Position(decl.End()).Offset
		fmt.Fprintf(&out, "%d %d %s\n", pos, end, text)
	}
	return out.Bytes()
}

// typeSpecsAlone prints, each alone, every type spec of the file with
// its Doc and Comment set to nil, as gopls's typeDeclContent prints the
// declaration of a type. It writes a line for each with where it starts
// and ends and what Fprint writes for it, in the order of ast.Inspect.
func typeSpecsAlone(config *printer.Config, fset *token.FileSet, file *ast.File) []byte {
	var out bytes.Buffer
	ast.Inspect(file, func(node ast.Node) bool {
		spec, ok := node.(*ast.TypeSpec)
		if !ok {
			return true
		}
		copied := *spec
		copied.Doc = nil
		copied.Comment = nil
		var buf bytes.Buffer
		text := "error"
		if err := config.Fprint(&buf, fset, &copied); err == nil {
			text = strconv.Quote(buf.String())
		}
		pos, end := fset.Position(spec.Pos()).Offset, fset.Position(spec.End()).Offset
		fmt.Fprintf(&out, "%d %d %s\n", pos, end, text)
		return true
	})
	return out.Bytes()
}

type recorder struct {
	out *bufio.Writer
	// root is the directory that the paths of file records are in.
	root string
	// absolute says that a record has the whole path of its file.
	absolute bool
}

func (r *recorder) write(input string, answer []byte, ok bool, hashed bool) {
	text := "error"
	if ok {
		text = strconv.Quote(string(answer))
	}
	if hashed {
		text = shorten(text)
	}
	fmt.Fprintf(r.out, "%s\t%s\n", strconv.Quote(input), strconv.Quote(text))
}

// shorten returns a long answer as its FNV-1a hash and its length, so
// that a record for a whole file is one short line. It is `shorten` in
// crates/recorded.
func shorten(text string) string {
	if len(text) <= 64 {
		return text
	}
	hash := fnv.New64a()
	hash.Write([]byte(text))
	return fmt.Sprintf("#%016x %d", hash.Sum64(), len(text))
}

// text records the answer for a source text.
func (r *recorder) text(header, src string) {
	out, ok := answer(header, []byte(src))
	r.write(header+"\n"+src, out, ok, false)
}

// file records the answer for the file at path under the root.
func (r *recorder) file(header, path string) {
	whole := filepath.Join(r.root, path)
	src, err := os.ReadFile(whole)
	check(err)
	out, ok := answer(header, src)
	if r.absolute {
		path = whole
	}
	r.write(header+" @"+filepath.ToSlash(path), out, ok, true)
}

// The headers that a text is recorded under: gofmt's own, the default
// of go/printer, and other modes, tab widths and indentations.
var headers = []string{
	"source",
	"print 0 8 0",
	"print 1 8 0",
	"print 1073741830 8 0",
	"print 4 4 1",
	"print 2 2 3",
	"print 1073741825 0 2",
	"print 6 1 0",
	"types 0 0 0",
	"types 6 8 0",
	"bare 0 0 0",
	"bare 6 8 0",
	"decls 0 8 0",
	"decls 6 8 0",
	"specs 1073741830 8 0",
	"specs 0 8 0",
}

// goFiles returns the paths under root of the files that have one of
// the suffixes, sorted.
func goFiles(root string, suffixes ...string) []string {
	var paths []string
	check(filepath.WalkDir(root, func(path string, entry fs.DirEntry, err error) error {
		if err != nil || entry.IsDir() {
			return err
		}
		for _, suffix := range suffixes {
			if strings.HasSuffix(path, suffix) {
				rel, err := filepath.Rel(root, path)
				check(err)
				paths = append(paths, rel)
				break
			}
		}
		return nil
	}))
	sort.Strings(paths)
	return paths
}

func main() {
	onlySeeds := flag.Bool("seeds", false, "record the seeds")
	onlyStd := flag.Bool("std", false, "record the files of the standard library")
	thirdParty := flag.String("third-party", "../../../../third_party/go/src", "the copy of Go's tests")
	n := flag.Int("n", 60000, "how many random texts to record")
	seed := flag.Int64("seed", 1, "the seed of the random texts")
	flag.Parse()
	out := bufio.NewWriterSize(os.Stdout, 1<<20)
	defer out.Flush()
	goroot := filepath.Join(runtime.GOROOT(), "src")
	if *onlyStd {
		r := &recorder{out: out, root: goroot, absolute: true}
		for _, path := range goFiles(goroot, ".go") {
			r.file("source", path)
			r.file("print 0 8 0", path)
			r.file("types 0 0 0", path)
			r.file("bare 0 0 0", path)
			r.file("decls 0 8 0", path)
			r.file("specs 1073741830 8 0", path)
		}
		return
	}
	r := &recorder{out: out, root: *thirdParty}
	base := testFiles(r.root)
	// random records a random text under a random header. A text that
	// is no whole file is one only for format.Source.
	random := func(random *rand.Rand, pool pools) {
		text, whole := mutate(random, pool, base)
		header := headers[random.Intn(len(headers))]
		if !whole && random.Intn(8) != 0 {
			header = "source"
		}
		r.text(header, text)
	}
	if *onlySeeds {
		for _, path := range goFiles(r.root, ".go", ".input", ".golden", ".raw", ".norm", ".x") {
			// The first four, and the types of signatures.
			for _, header := range append(headers[:4:4], headers[8:]...) {
				r.file(header, path)
			}
		}
		for _, text := range append(testTexts(r.root), written...) {
			for _, header := range headers {
				r.text(header, text)
			}
		}
		// A sweep is long, and only the settings of gofmt matter for it.
		for _, text := range sweeps() {
			r.text("source", text)
		}
		for _, input := range found {
			header, text, _ := strings.Cut(input, "\n")
			r.text(header, text)
		}
		// Whole files of the tests make long records, so the random
		// texts start from their declarations.
		var short pools
		for _, text := range base {
			short.add(partsOf([]byte(text), 1500))
		}
		source := rand.New(rand.NewSource(7))
		for range 500 {
			random(source, short)
		}
		return
	}
	source := rand.New(rand.NewSource(*seed))
	pool := declarations(goroot, source)
	for _, text := range base {
		pool.add(partsOf([]byte(text), 4000))
	}
	pool.files = append(pool.files, base...)
	pool.files = append(pool.files, written...)
	pool.files = append(pool.files, sweeps()...)
	for range *n {
		switch source.Intn(12) {
		case 0, 1, 2:
			r.text("source", importFile(source, pool.decls))
		default:
			random(source, pool)
		}
	}
}
