package main

import (
	"go/ast"
	"go/token"
	"go/types"
	"slices"
	"strconv"
	"strings"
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
		return n.TypeParams == nil || !lengthNamesParam(n)
	case *ast.FuncDecl:
		return n.Type.TypeParams == nil && !genericRecv(n.Recv)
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

// lengthNamesParam reports whether the length of an array type inside
// a generic type declaration has the name of one of its type
// parameters in it, unless the length is that name alone: only there
// can an expression have a value whose type is a type parameter, which
// the Rust checker does not check yet.
func lengthNamesParam(spec *ast.TypeSpec) bool {
	names := map[string]bool{}
	for _, field := range spec.TypeParams.List {
		for _, name := range field.Names {
			names[name.Name] = true
		}
	}
	found := false
	named := func(n ast.Node) bool {
		if id, _ := n.(*ast.Ident); id != nil {
			found = found || names[id.Name]
		}
		return !found
	}
	ast.Inspect(spec, func(n ast.Node) bool {
		if array, _ := n.(*ast.ArrayType); array != nil && array.Len != nil {
			if _, bare := array.Len.(*ast.Ident); !bare {
				ast.Inspect(array.Len, named)
			}
		}
		return !found
	})
	return found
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
// generic type and an index expression, which may give it type
// arguments. If go/types panics on such a package, overflows its
// stack or stays silent, nobody knows whether it would have reached
// that place, so the Rust checker may also decline the package: the
// record has both answers.
func mayDecline(files []*ast.File) bool {
	found, generic, indexed := false, false, false
	for _, file := range files {
		ast.Inspect(file, func(n ast.Node) bool {
			switch n := n.(type) {
			case *ast.Field:
				found = found || n.Tag != nil && !utf8Tag(n.Tag)
			case *ast.TypeSpec:
				generic = generic || n.TypeParams != nil
			case *ast.IndexExpr, *ast.IndexListExpr:
				indexed = true
			}
			return !found
		})
	}
	return found || generic && indexed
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
// A package is built when its files have no import of C, their
// function declarations have no type parameters and no receiver with
// type arguments, no length of an array inside a generic type names
// a type parameter of it, their statements, expressions and types
// are of the kinds of plain, go/types set out to make no instance of
// a generic alias (aliasGiven), and no struct type that it reached
// has a tag that is no UTF-8. The syntax is asked before go/types is
// (plainFiles).
func built(c *checked) bool {
	ok := !c.aliasGiven()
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

// indexed is the operand of an index expression, of either kind, or
// nil for another node.
func indexed(n ast.Node) ast.Expr {
	switch n := n.(type) {
	case *ast.IndexExpr:
		return n.X
	case *ast.IndexListExpr:
		return n.X
	}
	return nil
}

// aliasGiven reports whether go/types set out to make an instance of
// a generic alias, which the Rust checker does not make yet: it
// declines the package where go/types calls its instance for an
// alias. go/types then either made the instance, which is in
// Info.Instances, or counted the type arguments and found too many
// or too few, which is an error at the index expression. By then it
// has written the alias for the hash of the instance and so computed
// type sets.
func (c *checked) aliasGiven() bool {
	counted := map[token.Pos]bool{}
	for _, e := range c.errs {
		if strings.HasPrefix(e.Msg, "not enough type arguments for type ") ||
			strings.HasPrefix(e.Msg, "too many type arguments for type ") {
			counted[e.Pos] = true
		}
	}
	given := false
	c.walk(func(n ast.Node) {
		x := indexed(n)
		if x == nil {
			return
		}
		alias, _ := c.info.Types[x].Type.(*types.Alias)
		if alias == nil || alias.TypeParams().Len() == 0 || alias.TypeArgs().Len() != 0 {
			return
		}
		name, _ := x.(*ast.Ident)
		if sel, _ := x.(*ast.SelectorExpr); sel != nil {
			name = sel.Sel
		}
		_, made := c.info.Instances[name]
		given = given || made || counted[n.Pos()]
	})
	return given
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
