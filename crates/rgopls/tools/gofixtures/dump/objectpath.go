package main

import (
	"bufio"
	"context"
	"fmt"
	"go/ast"
	"go/token"
	"go/types"
	"math/rand"
	"strconv"
	"strings"
	"time"

	"golang.org/x/tools/go/types/objectpath"
	"golang.org/x/tools/gopls/internal/cache/parsego"
)

// An objectPathImporter finds the one package that a record brings
// along and package unsafe, and no other.
type objectPathImporter struct{ dep *types.Package }

func (i objectPathImporter) Import(path string) (*types.Package, error) {
	if path == "unsafe" {
		return types.Unsafe, nil
	}
	if i.dep != nil && path == i.dep.Path() {
		return i.dep, nil
	}
	return highlightImporter{}.Import(path)
}

// objectPathChecked is what go/types records of the file as the
// package path at go1.27 with the package dep to import, or nils
// where the checker panics or does not end.
func objectPathChecked(fset *token.FileSet, file *ast.File, path string, dep *types.Package) (*types.Package, *types.Info) {
	type answer struct {
		pkg  *types.Package
		info *types.Info
	}
	done := make(chan answer, 1)
	go func() {
		defer func() {
			if recover() != nil {
				done <- answer{}
			}
		}()
		info := &types.Info{
			Defs:      map[*ast.Ident]types.Object{},
			Uses:      map[*ast.Ident]types.Object{},
			Implicits: map[ast.Node]types.Object{},
		}
		conf := types.Config{
			GoVersion: "go1.27",
			Importer:  objectPathImporter{dep},
			Error:     func(error) {},
			Sizes:     types.SizesFor("gc", "amd64"),
		}
		pkg, _ := conf.Check(path, fset, []*ast.File{file}, info)
		done <- answer{pkg, info}
	}()
	select {
	case got := <-done:
		return got.pkg, got.info
	case <-time.After(5 * time.Second):
		return nil, nil
	}
}

// objectPaths is a word for each identifier of the file that has a
// name, in the order of ast.Inspect: its name, an equals sign, and the path that
// objectpath.For gives its object, "-" where it gives none, "?" for
// an identifier without an object, and "panic" where it panics.
func objectPaths(file *ast.File, info *types.Info) string {
	var words []string
	one := func(id *ast.Ident) (word string) {
		defer func() {
			if recover() != nil {
				word = "panic"
			}
		}()
		obj := info.ObjectOf(id)
		if obj == nil {
			return "?"
		}
		path, err := objectpath.For(obj)
		if err != nil {
			return "-"
		}
		return string(path)
	}
	ast.Inspect(file, func(n ast.Node) bool {
		// The file that Go's parser makes when it gives up has a
		// name that is no text.
		if id, ok := n.(*ast.Ident); ok && id.Name != "" {
			words = append(words, id.Name+"="+one(id))
		}
		return true
	})
	return strings.Join(words, " ")
}

// recordObjectPaths writes the records of the seeds and of 200 edited
// files of the gopls module in src and n more: the length of the
// text of a package q to import, a line feed, that text and the
// text of the file, and the object paths of the identifiers of the
// file. A text that Go's checker dies on has no record.
func recordObjectPaths(out *bufio.Writer, src string, n int) {
	record := func(dep, text string) {
		fset := token.NewFileSet()
		var imported *types.Package
		if dep != "" {
			pgf, _ := parsego.Parse(context.Background(), fset, "file:///f/q.go", []byte(dep), parsego.Full, false)
			imported, _ = objectPathChecked(fset, pgf.File, "q", nil)
			if imported == nil {
				return
			}
		}
		pgf, _ := parsego.Parse(context.Background(), fset, "file:///f/h.go", []byte(text), parsego.Full, false)
		_, info := objectPathChecked(fset, pgf.File, "p", imported)
		if info == nil {
			return
		}
		question := strconv.Itoa(len(dep)) + "\n" + dep + text
		fmt.Fprintf(out, "%s\t%s\n", strconv.Quote(question), strconv.Quote(objectPaths(pgf.File, info)))
	}
	for _, seed := range objectPathSeeds {
		record(seed[0], seed[1])
	}
	for _, seed := range highlightSeeds {
		record("", seed)
	}
	for _, seed := range append(foldingSeeds, enclosingSeeds...) {
		record("", seed)
	}
	short := foldingCorpus(src, 1500)
	edits := rand.New(rand.NewSource(14))
	for range 200 {
		record("", enclosingEdited(edits, short[edits.Intn(len(short))]))
	}
	if n == 0 {
		return
	}
	corpus := foldingCorpus(src, 30000)
	for range n {
		record("", enclosingEdited(edits, corpus[edits.Intn(len(corpus))]))
	}
}
