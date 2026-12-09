package main

import (
	"go/ast"
	"go/token"
	"go/types"
)

// built reports whether the Rust checker checks the package: the rule
// is the same as `built` in the crate's `src/built.rs`, and the
// records hold both sides to it.
//
// A package is built when its files have only constant declarations,
// their expressions are of the kinds listed here, and no call that the
// checker reached names a built-in function.
func built(c *checked) bool {
	ok := true
	c.walk(func(n ast.Node) {
		switch n := n.(type) {
		case *ast.File, *ast.Comment, *ast.CommentGroup, *ast.BadDecl, *ast.ValueSpec:
		case *ast.GenDecl:
			ok = ok && n.Tok == token.CONST
		case *ast.BadExpr, *ast.Ident, *ast.BasicLit, *ast.ParenExpr, *ast.UnaryExpr, *ast.BinaryExpr, *ast.StarExpr:
		case *ast.CallExpr:
			if id, _ := ast.Unparen(n.Fun).(*ast.Ident); id != nil {
				if _, called := c.info.Uses[id].(*types.Builtin); called {
					ok = false
				}
			}
		default:
			ok = false
		}
	})
	return ok
}
