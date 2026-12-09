package main

import (
	"go/ast"
	"go/token"
	"go/types"
)

// plain reports whether the Rust checker checks a node of this kind,
// as far as the syntax alone says.
func plain(n ast.Node) bool {
	switch n := n.(type) {
	case *ast.File, *ast.Comment, *ast.CommentGroup, *ast.BadDecl, *ast.ValueSpec:
	case *ast.GenDecl:
		return n.Tok == token.CONST || n.Tok == token.VAR
	case *ast.BadExpr, *ast.Ident, *ast.BasicLit, *ast.ParenExpr, *ast.UnaryExpr, *ast.BinaryExpr, *ast.StarExpr, *ast.CallExpr:
	default:
		return false
	}
	return true
}

// built reports whether the Rust checker checks the package: the rule
// is the same as `built` in the crate's `src/built.rs`, and the
// records hold both sides to it.
//
// A package is built when its files have only constant and variable
// declarations, their expressions are of the kinds of plain, and no
// call that the checker reached names a built-in function.
func built(c *checked) bool {
	ok := true
	c.walk(func(n ast.Node) {
		ok = ok && plain(n)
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
