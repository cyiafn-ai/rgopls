package main

import (
	"cmp"
	"fmt"
	"go/ast"
	"go/constant"
	"go/parser"
	"go/token"
	"go/types"
	"os"
	"reflect"
	"runtime/debug"
	"slices"
	"strings"
	"unsafe"
)

// unbuilt is the answer for a package that the Rust checker does not
// check yet.
const unbuilt = "unbuilt"

// checked is a package after go/types has seen it.
type checked struct {
	fset  *token.FileSet
	files []*ast.File
	info  *types.Info
	pkg   *types.Package
	errs  []types.Error
}

// parse reads the sources as the files a.go, b.go and so on, the way
// gopls parses a file.
func parse(sources []string) (*token.FileSet, []*ast.File) {
	fset := token.NewFileSet()
	var files []*ast.File
	for i, source := range sources {
		name := string(rune('a'+i)) + ".go"
		file, _ := parser.ParseFile(fset, name, source, parser.AllErrors|parser.ParseComments|parser.SkipObjectResolution)
		files = append(files, file)
	}
	return fset, files
}

// check runs go/types over the sources for the language version.
func check(version string, sources []string) *checked {
	fset, files := parse(sources)
	c := &checked{fset: fset, files: files}
	c.info = &types.Info{
		Types:        map[ast.Expr]types.TypeAndValue{},
		Instances:    map[*ast.Ident]types.Instance{},
		Defs:         map[*ast.Ident]types.Object{},
		Uses:         map[*ast.Ident]types.Object{},
		Implicits:    map[ast.Node]types.Object{},
		Selections:   map[*ast.SelectorExpr]*types.Selection{},
		Scopes:       map[ast.Node]*types.Scope{},
		FileVersions: map[*ast.File]string{},
	}
	conf := types.Config{GoVersion: version, Error: func(err error) { c.errs = append(c.errs, err.(types.Error)) }}
	c.pkg, _ = conf.Check("p", fset, files, c.info)
	return c
}

// at is a position as the letter of its file and the offset in it, or
// the bare number of a position that no file has: the parser puts the
// end of a missing expression there.
func (c *checked) at(pos token.Pos) string {
	if !pos.IsValid() {
		return "-"
	}
	file := c.fset.File(pos)
	if file == nil {
		return fmt.Sprintf("+%d", pos)
	}
	return fmt.Sprintf("%c%d", file.Name()[0], file.Offset(pos))
}

// value is a constant as its kind and its exact text.
func value(v constant.Value) string {
	if v == nil {
		return "-"
	}
	return fmt.Sprintf("%d:%s", v.Kind(), v.ExactString())
}

// object describes an object: its text, where it is declared, the scope
// that holds it and the value of a constant.
func (c *checked) object(obj types.Object) string {
	if obj == nil {
		return "nil"
	}
	text := types.ObjectString(obj, nil) + " @" + c.at(obj.Pos()) + " in " + c.scope(obj.Parent())
	if k, ok := obj.(*types.Const); ok {
		text += " =" + value(k.Val())
	}
	if v, ok := obj.(*types.Var); ok {
		text += fmt.Sprintf(" kind=%d", v.Kind())
		if v.Embedded() {
			text += " embedded"
		}
	}
	return text
}

// scope names a scope by what it belongs to, and a scope inside a file
// by where it starts and ends.
func (c *checked) scope(scope *types.Scope) string {
	switch scope {
	case nil:
		return "none"
	case types.Universe:
		return "universe"
	case c.pkg.Scope():
		return "package"
	}
	for i, file := range c.files {
		if c.info.Scopes[file] == scope {
			return fmt.Sprintf("file %c", 'a'+i)
		}
	}
	return fmt.Sprintf("scope %s..%s", c.at(scope.Pos()), c.at(scope.End()))
}

// inner lists the scopes inside the scope, each after the one it is in:
// where it is, whether it is the scope of a function, and its names,
// each with the place from which it is seen.
func (c *checked) inner(scope *types.Scope, out []string) []string {
	for i := range scope.NumChildren() {
		child := scope.Child(i)
		isFunc := reflect.ValueOf(child).Elem().FieldByName("isFunc").Bool()
		var names []string
		for _, name := range child.Names() {
			object := reflect.ValueOf(child.Lookup(name)).Elem().FieldByName("object")
			seen := token.Pos(object.FieldByName("scopePos_").Int())
			names = append(names, name+"@"+c.at(seen))
		}
		out = append(out, fmt.Sprintf("%s func=%v children=%d %s", c.scope(child), isFunc, child.NumChildren(),
			strings.Join(names, ",")))
		out = c.inner(child, out)
	}
	return out
}

// implicits lists the objects that are declared without a name, with
// the node that declares each, and the scope recorded for each
// function type.
func (c *checked) implicits() string {
	var out []string
	c.walk(func(n ast.Node) {
		if obj, ok := c.info.Implicits[n]; ok {
			out = append(out, fmt.Sprintf("%s:%s %s", c.at(n.Pos()), c.at(n.End()), c.object(obj)))
		}
		if _, ok := n.(*ast.File); ok {
			return
		}
		if scope, ok := c.info.Scopes[n]; ok {
			out = append(out, fmt.Sprintf("%s:%s %s", c.at(n.Pos()), c.at(n.End()), c.scope(scope)))
		}
	})
	return strings.Join(out, "\n")
}

// sets lists the type set that each interface type as written ended
// with: its methods, each with the place that declares it, its terms,
// and whether it is limited to comparable types. go/types computes a
// type set when it is first asked for and keeps it, so the set of an
// interface inside itself says who asked first.
func (c *checked) sets() string {
	var out []string
	c.walk(func(n ast.Node) {
		written, ok := n.(*ast.InterfaceType)
		if !ok {
			return
		}
		face, ok := c.info.Types[written].Type.(*types.Interface)
		if !ok {
			return
		}
		var methods []string
		for i := range face.NumMethods() {
			m := face.Method(i)
			methods = append(methods, types.ObjectString(m, nil)+"@"+c.at(m.Pos()))
		}
		set := reflect.ValueOf(face).Elem().FieldByName("tset").Elem()
		out = append(out, fmt.Sprintf("%s:%s [%s] %s comparable=%v", c.at(n.Pos()), c.at(n.End()),
			strings.Join(methods, "; "), terms(set.FieldByName("terms")), set.FieldByName("comparable").Bool()))
	})
	return strings.Join(out, "\n")
}

// selections lists what each selector expression selects: Go's text
// of the selection, the object, the way to it and whether a pointer
// was followed.
func (c *checked) selections() string {
	var out []string
	c.walk(func(n ast.Node) {
		x, ok := n.(*ast.SelectorExpr)
		if !ok {
			return
		}
		if sel, ok := c.info.Selections[x]; ok {
			out = append(out, fmt.Sprintf("%s:%s %s -> %s index=%v indirect=%v", c.at(x.Pos()), c.at(x.End()),
				types.SelectionString(sel, nil), c.object(sel.Obj()), sel.Index(), sel.Indirect()))
		}
	})
	return strings.Join(out, "\n")
}

// terms writes the list of terms of a type set, which go/types does
// not export: "all" for every type, or the terms in braces.
func terms(list reflect.Value) string {
	var out []string
	for i := range list.Len() {
		term := list.Index(i).Elem()
		typ := term.FieldByName("typ")
		if typ.IsNil() {
			return "all"
		}
		tilde := ""
		if term.FieldByName("tilde").Bool() {
			tilde = "~"
		}
		of := reflect.NewAt(typ.Type(), unsafe.Pointer(typ.UnsafeAddr())).Elem().Interface().(types.Type)
		out = append(out, tilde+types.TypeString(of, nil))
	}
	return "{" + strings.Join(out, " | ") + "}"
}

// errors lists what the checker reported, in the order it did. A byte
// of a message that is no UTF-8 is written as U+FFFD, which is what a
// message is in JSON. Go reports the labels of a body that nothing
// uses in the order of a map, so a run of those in one body is
// written in the order of their places.
func (c *checked) errors() string {
	var out []string
	errs := slices.Clone(c.errs)
	code := func(e types.Error) int64 { return reflect.ValueOf(e).FieldByName("go116code").Int() }
	for at := 0; at < len(errs); {
		end := at
		for end < len(errs) && code(errs[end]) == unusedLabel && c.body(errs[end].Pos) == c.body(errs[at].Pos) {
			end++
		}
		slices.SortStableFunc(errs[at:end], func(a, b types.Error) int { return cmp.Compare(a.Pos, b.Pos) })
		at = max(end, at+1)
	}
	for _, e := range errs {
		fields := reflect.ValueOf(e)
		start := token.Pos(fields.FieldByName("go116start").Int())
		end := token.Pos(fields.FieldByName("go116end").Int())
		soft := ""
		if e.Soft {
			soft = " soft"
		}
		out = append(out, fmt.Sprintf("%s [%s %s] %d%s %s", c.at(e.Pos), c.at(start), c.at(end),
			fields.FieldByName("go116code").Int(), soft, string([]rune(e.Msg))))
	}
	return strings.Join(out, "\n")
}

// body is the innermost function, declared or literal, around pos:
// the labels of one body are reported together.
func (c *checked) body(pos token.Pos) ast.Node {
	var found ast.Node
	c.walk(func(n ast.Node) {
		switch n.(type) {
		case *ast.FuncDecl, *ast.FuncLit:
			if n.Pos() <= pos && pos < n.End() {
				found = n
			}
		}
	})
	return found
}

// unusedLabel is the code of Go's error for a label that nothing
// uses.
const unusedLabel = 122

// walk shows every node of every file in source order.
func (c *checked) walk(see func(ast.Node)) {
	for _, file := range c.files {
		ast.Inspect(file, func(n ast.Node) bool {
			if n != nil {
				see(n)
			}
			return true
		})
	}
}

// typesOf lists the mode, the type and the value recorded for each
// expression.
func (c *checked) typesOf() string {
	var out []string
	c.walk(func(n ast.Node) {
		x, ok := n.(ast.Expr)
		if !ok {
			return
		}
		if tv, ok := c.info.Types[x]; ok {
			mode := reflect.ValueOf(tv).FieldByName("mode").Uint()
			out = append(out, fmt.Sprintf("%s:%s %d %s %s", c.at(x.Pos()), c.at(x.End()), mode,
				types.TypeString(tv.Type, nil), value(tv.Value)))
		}
	})
	return strings.Join(out, "\n")
}

// idents lists the objects that a map of the result holds for the
// identifiers.
func (c *checked) idents(of map[*ast.Ident]types.Object) string {
	var out []string
	c.walk(func(n ast.Node) {
		if id, ok := n.(*ast.Ident); ok {
			if obj, ok := of[id]; ok {
				out = append(out, c.at(id.Pos())+" "+c.object(obj))
			}
		}
	})
	return strings.Join(out, "\n")
}

// scopes lists the objects of the package, the scopes of the files with
// the scopes inside them, and the order in which the variables get
// their values: for each step the
// variables, and the place and the text of the value, with U+FFFD for
// a byte that is no UTF-8.
func (c *checked) scopes() string {
	pkg := c.pkg.Scope()
	out := []string{fmt.Sprintf("%s complete=%v children=%d", c.pkg.Name(), c.pkg.Complete(), pkg.NumChildren())}
	for _, name := range pkg.Names() {
		out = append(out, c.object(pkg.Lookup(name)))
	}
	for i, file := range c.files {
		scope := c.info.Scopes[file]
		if scope == nil {
			out = append(out, fmt.Sprintf("%c none", 'a'+i))
			continue
		}
		out = append(out, fmt.Sprintf("%c %s..%s children=%d %s version=%s", 'a'+i, c.at(scope.Pos()), c.at(scope.End()),
			scope.NumChildren(), strings.Join(scope.Names(), ","), c.info.FileVersions[file]))
		out = c.inner(scope, out)
	}
	for _, init := range c.info.InitOrder {
		var lhs []string
		for _, v := range init.Lhs {
			lhs = append(lhs, c.object(v))
		}
		out = append(out, fmt.Sprintf("init %s = %s %s", strings.Join(lhs, ", "), c.at(init.Rhs.Pos()), string([]rune(types.ExprString(init.Rhs)))))
	}
	return strings.Join(out, "\n")
}

// observeCheck is the answer of a record "check": the program is
// v=VERSION and one escaped source per file. The answer has a part for
// the errors, the expressions, the identifiers that declare, the
// identifiers that use, the scopes, the objects without a name with
// the scopes of the function types, the type sets of the interface
// types, and the selections, each shortened by itself so that a
// difference names its part.
func observeCheck(_ string, program []string) (answer string) {
	version := strings.TrimPrefix(program[0], "v=")
	var sources []string
	for _, word := range program[1:] {
		sources = append(sources, unescape(word))
	}
	_, files := parse(sources)
	defer func() {
		if r := recover(); r != nil {
			if os.Getenv("GOFIXTURES_WHY") != "" {
				fmt.Fprintln(os.Stderr, r, string(debug.Stack()))
			}
			answer = panicked
			if mayDecline(files) {
				answer += "\nor\n" + unbuilt
			}
		}
	}()
	if namesRing(files) {
		return endless
	}
	if !plainFiles(files) {
		return unbuilt
	}
	c := check(version, sources)
	if !built(c) {
		return unbuilt
	}
	parts := []string{c.errors(), c.typesOf(), c.idents(c.info.Defs), c.idents(c.info.Uses), c.scopes(), c.implicits(), c.sets(), c.selections()}
	if full {
		return strings.Join(parts, "\n--\n")
	}
	for i, part := range parts {
		parts[i] = shorten(part)
	}
	return strings.Join(parts, " | ")
}
