package main

import (
	"go/ast"
	"go/token"
	"go/types"
	"slices"
)

// plain reports whether the Rust checker checks a node of this kind,
// as far as the syntax alone says.
func plain(n ast.Node) bool {
	switch n := n.(type) {
	case *ast.File, *ast.Comment, *ast.CommentGroup, *ast.BadDecl, *ast.ValueSpec:
	case *ast.GenDecl:
		return n.Tok == token.CONST || n.Tok == token.VAR || n.Tok == token.TYPE
	case *ast.TypeSpec:
		return n.TypeParams == nil
	case *ast.BadExpr, *ast.Ident, *ast.BasicLit, *ast.ParenExpr, *ast.UnaryExpr, *ast.BinaryExpr, *ast.StarExpr, *ast.CallExpr:
	case *ast.ArrayType, *ast.MapType, *ast.ChanType, *ast.Ellipsis:
	default:
		return false
	}
	return true
}

// plainFiles reports whether the Rust checker checks the files, as
// far as their syntax says: every node is of a kind of plain.
func plainFiles(files []*ast.File) bool {
	ok := true
	for _, file := range files {
		ast.Inspect(file, func(n ast.Node) bool {
			ok = ok && (n == nil || plain(n))
			return ok
		})
	}
	return ok
}

// panicked is the answer for a package that go/types panics on. The
// Rust checker says of such a package that it is stuck.
const panicked = "panic"

// callsBuiltin reports whether a call in the files names a function
// by a name that the universe has for a built-in function. If
// go/types panics on such a package, nobody knows whether it would
// have reached the call, so the Rust checker may also decline the
// package: the record has both answers.
func callsBuiltin(files []*ast.File) bool {
	found := false
	for _, file := range files {
		ast.Inspect(file, func(n ast.Node) bool {
			if call, _ := n.(*ast.CallExpr); call != nil {
				if id, _ := ast.Unparen(call.Fun).(*ast.Ident); id != nil {
					_, builtin := types.Universe.Lookup(id.Name).(*types.Builtin)
					found = found || builtin
				}
			}
			return !found
		})
	}
	return found
}

// built reports whether the Rust checker checks the package: the rule
// is the same as `built` in the crate's `src/built.rs`, and the
// records hold both sides to it.
//
// A package is built when its files have only constant, variable and
// type declarations, their expressions and types are of the kinds of
// plain, and no call that the checker reached names a built-in
// function. The syntax is asked before go/types is (plainFiles).
func built(c *checked) bool {
	ok := true
	c.walk(func(n ast.Node) {
		if call, _ := n.(*ast.CallExpr); call != nil {
			if id, _ := ast.Unparen(call.Fun).(*ast.Ident); id != nil {
				if _, called := c.info.Uses[id].(*types.Builtin); called {
					ok = false
				}
			}
		}
	})
	return ok
}

// endless is the answer for a package on which go/types may never
// end, so it is not asked.
const endless = "endless"

// namesRing reports whether type declarations name each other in a
// ring that has a right-hand side in parentheses. go/types 1.27 finds
// a ring of bare names before it checks anything, but not one behind
// parentheses, and then never ends when a value of such a type is
// used. The Rust tests apply the same rule (`ring` in
// `src/tests/render.rs`).
//
// A name stands for the first type declaration of it, whatever else
// the package declares under the name.
func namesRing(files []*ast.File) bool {
	first := map[string]*ast.TypeSpec{}
	var specs []*ast.TypeSpec
	for _, file := range files {
		for _, decl := range file.Decls {
			gen, _ := decl.(*ast.GenDecl)
			if gen == nil {
				continue
			}
			for _, spec := range gen.Specs {
				if spec, ok := spec.(*ast.TypeSpec); ok {
					specs = append(specs, spec)
					if first[spec.Name.Name] == nil {
						first[spec.Name.Name] = spec
					}
				}
			}
		}
	}
	for _, spec := range specs {
		var path []*ast.TypeSpec
		for spec != nil && !slices.Contains(path, spec) {
			path = append(path, spec)
			name, _ := ast.Unparen(spec.Type).(*ast.Ident)
			if name == nil {
				spec = nil
			} else {
				spec = first[name.Name]
			}
		}
		for at := slices.Index(path, spec); spec != nil && at < len(path); at++ {
			if _, paren := path[at].Type.(*ast.ParenExpr); paren {
				return true
			}
		}
	}
	return false
}
