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

// plainVar reports whether the declaration declares variables or
// types with syntax that the Rust checker checks.
func plainVar(gen *ast.GenDecl) bool {
	ok := gen.Tok == token.VAR || gen.Tok == token.TYPE
	ast.Inspect(gen, func(n ast.Node) bool {
		ok = ok && (n == nil || plain(n))
		return ok
	})
	return ok
}

// plainFunc reports whether the declaration is of a function with a
// body that the Rust checker checks.
func plainFunc(decl ast.Decl) bool {
	fn, ok := decl.(*ast.FuncDecl)
	if !ok || fn.Body == nil {
		return false
	}
	ok = true
	ast.Inspect(fn, func(n ast.Node) bool {
		ok = ok && (n == nil || plain(n))
		return ok
	})
	return ok
}

// fromGo returns the constant declarations of Go's own source tree and
// the variable, type and function declarations that the Rust checker checks,
// each as its text: real declarations for the random packages to hold. A
// declaration of more than 400 bytes is left out, and one that the
// parser found no end of.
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
			if !ok && !plainFunc(decl) || ok && gen.Tok != token.CONST && !plainVar(gen) {
				continue
			}
			start, end := fset.Position(decl.Pos()).Offset, fset.Position(decl.End()).Offset
			if start < end && end-start <= 400 {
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
