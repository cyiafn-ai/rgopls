package main

import (
	"go/ast"
	"go/parser"
	"go/token"
	"io/fs"
	"os"
	"path/filepath"
	"runtime"
	"sort"
	"strings"
)

// fromGo returns the constant declarations of Go's own source tree,
// each as its text: real declarations for the random packages to hold.
// A declaration of more than 400 bytes is left out.
func fromGo() []string {
	seen := map[string]bool{}
	root := filepath.Join(runtime.GOROOT(), "src")
	_ = filepath.WalkDir(root, func(path string, entry fs.DirEntry, err error) error {
		if err != nil || entry.IsDir() || !strings.HasSuffix(path, ".go") {
			return nil
		}
		source, err := os.ReadFile(path)
		if err != nil {
			return nil
		}
		fset := token.NewFileSet()
		file, _ := parser.ParseFile(fset, path, source, parser.SkipObjectResolution)
		if file == nil {
			return nil
		}
		for _, decl := range file.Decls {
			gen, ok := decl.(*ast.GenDecl)
			if !ok || gen.Tok != token.CONST {
				continue
			}
			start, end := fset.Position(gen.Pos()).Offset, fset.Position(gen.End()).Offset
			if end-start <= 400 {
				seen[string(source[start:end])] = true
			}
		}
		return nil
	})
	var out []string
	for text := range seen {
		out = append(out, text)
	}
	sort.Strings(out)
	return out
}
