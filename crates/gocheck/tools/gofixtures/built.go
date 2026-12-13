package main

import (
	"go/ast"
	"go/token"
	"go/types"
	"slices"
	"strconv"
	"unicode/utf8"
)

// plain reports whether the Rust checker checks a node of this kind,
// as far as the syntax alone says.
func plain(n ast.Node) bool {
	switch n := n.(type) {
	case *ast.File, *ast.Comment, *ast.CommentGroup, *ast.BadDecl, *ast.ValueSpec:
	case *ast.GenDecl:
		return n.Tok == token.CONST || n.Tok == token.VAR || n.Tok == token.TYPE || n.Tok == token.IMPORT
	case *ast.ImportSpec:
		// The C of cgo is not built.
		path, err := strconv.Unquote(n.Path.Value)
		return err != nil || path != "C"
	case *ast.TypeSpec:
	case *ast.FuncDecl:
		// A method with type parameters of its own is generic too.
		return !genericRecv(n.Recv) && (n.Type.TypeParams == nil || n.Recv.NumFields() == 0)
	case *ast.BadStmt, *ast.EmptyStmt, *ast.ExprStmt, *ast.SendStmt, *ast.IncDecStmt, *ast.AssignStmt, *ast.GoStmt,
		*ast.DeferStmt, *ast.ReturnStmt, *ast.BlockStmt, *ast.DeclStmt:
		// Statements that go straight on.
	case *ast.IfStmt, *ast.SwitchStmt, *ast.CaseClause, *ast.ForStmt, *ast.BranchStmt, *ast.LabeledStmt:
	case *ast.TypeSwitchStmt, *ast.SelectStmt, *ast.CommClause, *ast.RangeStmt:
	case *ast.BadExpr, *ast.Ident, *ast.BasicLit, *ast.ParenExpr, *ast.UnaryExpr, *ast.BinaryExpr, *ast.StarExpr, *ast.CallExpr:
	case *ast.SelectorExpr:
	case *ast.CompositeLit, *ast.KeyValueExpr, *ast.FuncLit:
	case *ast.IndexExpr, *ast.IndexListExpr, *ast.SliceExpr, *ast.TypeAssertExpr:
	case *ast.ArrayType, *ast.MapType, *ast.ChanType, *ast.Ellipsis:
	case *ast.StructType, *ast.FieldList, *ast.Field, *ast.FuncType:
	case *ast.InterfaceType:
		return sortable(n)
	default:
		return false
	}
	return true
}

// genericRecv reports whether a receiver has type arguments, which
// declare type parameters.
func genericRecv(recv *ast.FieldList) bool {
	if recv == nil || len(recv.List) == 0 {
		return false
	}
	base := ast.Unparen(recv.List[0].Type)
	if star, _ := base.(*ast.StarExpr); star != nil {
		base = ast.Unparen(star.X)
	}
	switch base.(type) {
	case *ast.IndexExpr, *ast.IndexListExpr:
		return true
	}
	return false
}

// sortable reports whether the methods of an interface type stay in
// an order that the Rust checker knows when go/types sorts them by
// name: there are no more than 12, or no two have one name. Go
// reports the second of two methods of one name, and for more than 12
// its sort, which is not stable, decides which that is.
func sortable(written *ast.InterfaceType) bool {
	names := map[string]bool{}
	kept, twice := 0, false
	for _, field := range written.Methods.List {
		for _, name := range field.Names {
			if name.Name != "_" {
				kept++
				twice = twice || names[name.Name]
				names[name.Name] = true
			}
		}
	}
	return kept <= 12 || !twice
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

// mayDecline reports whether the files have what the Rust checker
// declines once it reaches it: a struct tag that is no UTF-8, or a
// function with type parameters, which a name may stand for. If
// go/types panics on such a package, overflows its stack or stays
// silent, nobody knows whether it would have reached that place, so
// the Rust checker may also decline the package: the record has both
// answers.
func mayDecline(files []*ast.File) bool {
	found := false
	for _, file := range files {
		ast.Inspect(file, func(n ast.Node) bool {
			switch n := n.(type) {
			case *ast.Field:
				found = found || n.Tag != nil && !utf8Tag(n.Tag)
			case *ast.FuncDecl:
				found = found || n.Type.TypeParams != nil
			}
			return !found
		})
	}
	return found
}

// utf8Tag reports whether the tag of a field is UTF-8 once it is
// unquoted, or no string at all.
func utf8Tag(lit *ast.BasicLit) bool {
	tag, err := strconv.Unquote(lit.Value)
	return err != nil || utf8.ValidString(tag)
}

// built reports whether the Rust checker checks the package: the rule
// is the same as `built` in the crate's `src/built.rs`, and the
// records hold both sides to it.
//
// A package is built when its files have no import of C, no method
// has type parameters of its own or a receiver with type arguments,
// their statements, expressions and types are of the kinds of plain,
// no name stands for a function with type parameters (usesGeneric),
// and no struct type that it reached has a tag that is no UTF-8. The
// syntax is asked before go/types is (plainFiles).
func built(c *checked) bool {
	ok := !c.usesGeneric()
	c.walk(func(n ast.Node) {
		if written, _ := n.(*ast.StructType); written != nil && written.Fields != nil {
			if _, reached := c.info.Types[written]; reached {
				for _, field := range written.Fields.List {
					ok = ok && (field.Tag == nil || utf8Tag(field.Tag))
				}
			}
		}
	})
	return ok
}

// usesGeneric reports whether a name of the package stands for a
// function with type parameters: the Rust checker checks a generic
// function where it is declared and declines the package that uses
// one.
func (c *checked) usesGeneric() bool {
	for _, obj := range c.info.Uses {
		if fn, _ := obj.(*types.Func); fn != nil {
			if sig, _ := fn.Type().(*types.Signature); sig != nil && sig.TypeParams().Len() > 0 {
				return true
			}
		}
	}
	return false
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
