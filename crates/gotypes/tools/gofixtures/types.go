package main

import (
	"fmt"
	"go/constant"
	"go/token"
	"go/types"
	"slices"
	"strings"
	"unsafe"
)

// setType gives an object a type. A variable starts with its object.
//
//go:linkname setType go/types.(*object).setType
func setType(obj unsafe.Pointer, typ types.Type)

// A machine runs a program of types.
type machine struct {
	// pkgs are the packages a word names by number. 0 is no package.
	pkgs  []*types.Package
	stack []any
	// kept are the values a word keeps by number, and ctxts the
	// contexts a word names by number. 0 is no context.
	kept  map[int]any
	ctxts []*types.Context
}

func newMachine() *machine {
	return &machine{kept: map[int]any{}, ctxts: []*types.Context{nil, types.NewContext(), types.NewContext(),
		types.NewContext()}, pkgs: []*types.Package{
		nil,
		types.NewPackage("example.com/a", "a"),
		types.NewPackage("example.com/long/b", "b"),
		types.NewPackage("", "c"),
		types.NewPackage("sync/atomic", "atomic"),
		types.NewPackage("internal/runtime/atomic", "atomic"),
	}}
}

func (m *machine) pop() any {
	top := m.stack[len(m.stack)-1]
	m.stack = m.stack[:len(m.stack)-1]
	return top
}

// typ pops a type. The word niltype leaves no type there.
func (m *machine) typ() types.Type {
	t, _ := m.pop().(types.Type)
	return t
}

func (m *machine) object() types.Object { return m.pop().(types.Object) }

// popN pops n values and returns them in the order they were pushed.
func popN[T any](m *machine, n int) []T {
	if n == 0 {
		return nil
	}
	list := make([]T, n)
	for i := n - 1; i >= 0; i-- {
		list[i] = m.pop().(T)
	}
	return list
}

// declared returns the object that declares a type.
func declared(t types.Type) types.Object {
	switch t := t.(type) {
	case *types.Named:
		return t.Obj()
	case *types.Alias:
		return t.Obj()
	case *types.TypeParam:
		return t.Obj()
	}
	panic("no object")
}

// run runs a program and returns what it leaves on top of the stack.
func run(program []string) (top any, m *machine) {
	m = newMachine()
	for _, word := range program {
		parts := strings.Split(word, ":")
		arg := func(i int) string { return unescape(parts[i]) }
		num := func(i int) int { return number(parts[i]) }
		pkg := func(i int) *types.Package { return m.pkgs[num(i)] }
		var result any
		switch parts[0] {
		case "basic":
			result = types.Typ[num(1)]
		case "univ":
			result = types.Universe.Lookup(arg(1)).Type()
		case "univobj":
			result = types.Universe.Lookup(arg(1))
		case "unsafeobj":
			result = types.Unsafe.Scope().Lookup(arg(1))
		case "niltype":
			result = nil
		case "array":
			result = types.NewArray(m.typ(), int64(num(1)))
		case "slice":
			result = types.NewSlice(m.typ())
		case "pointer":
			result = types.NewPointer(m.typ())
		case "map":
			elem := m.typ()
			result = types.NewMap(m.typ(), elem)
		case "chan":
			result = types.NewChan(types.ChanDir(num(1)), m.typ())
		case "var":
			result = types.NewVar(token.NoPos, pkg(1), arg(2), m.typ())
		case "param":
			result = types.NewParam(token.NoPos, pkg(1), arg(2), m.typ())
		case "field":
			result = types.NewField(token.NoPos, pkg(1), arg(2), m.typ(), num(3) == 1)
		case "const":
			result = types.NewConst(token.NoPos, pkg(1), arg(2), m.typ(), constant.MakeInt64(int64(num(3))))
		case "pkgname":
			result = types.NewPkgName(token.NoPos, pkg(1), arg(2), pkg(3))
		case "label":
			result = types.NewLabel(token.NoPos, pkg(1), arg(2))
		case "tname":
			result = types.NewTypeName(token.NoPos, pkg(1), arg(2), nil)
		case "func":
			sig, _ := m.typ().(*types.Signature)
			result = types.NewFunc(token.NoPos, pkg(1), arg(2), sig)
		case "struct":
			var tags []string
			for _, tag := range parts[2:] {
				tags = append(tags, unescape(tag))
			}
			result = types.NewStruct(popN[*types.Var](m, num(1)), tags)
		case "sig":
			// sig:params:results:variadic:receiver:receiver type
			// parameters:type parameters, pushed in the reverse order.
			results := types.NewTuple(popN[*types.Var](m, num(2))...)
			params := types.NewTuple(popN[*types.Var](m, num(1))...)
			tparams := popN[*types.TypeParam](m, num(6))
			rparams := popN[*types.TypeParam](m, num(5))
			var recv *types.Var
			if num(4) == 1 {
				recv = m.pop().(*types.Var)
			}
			result = types.NewSignatureType(recv, rparams, tparams, params, results, num(3) == 1)
		case "tuple":
			// No variable is no tuple, which Go writes as "()".
			vars := popN[*types.Var](m, num(1))
			if len(vars) == 0 {
				panic("no tuple")
			}
			result = types.NewTuple(vars...)
		case "iface":
			embeddeds := popN[types.Type](m, num(2))
			result = types.NewInterfaceType(popN[*types.Func](m, num(1)), embeddeds)
		case "implicit":
			// The interface without methods and embedded types is one
			// value in Go, which must stay as it is.
			iface := m.typ().(*types.Interface)
			if iface.NumExplicitMethods()+iface.NumEmbeddeds() == 0 {
				panic("the empty interface")
			}
			iface.MarkImplicit()
			result = iface
		case "named":
			underlying := m.typ()
			result = types.NewNamed(m.pop().(*types.TypeName), underlying, nil)
		case "setunder":
			underlying := m.typ()
			named := m.typ().(*types.Named)
			named.SetUnderlying(underlying)
			result = named
		case "addmethod":
			method := m.pop().(*types.Func)
			named := m.typ().(*types.Named)
			named.AddMethod(method)
			result = named
		case "tparam":
			constraint := m.typ()
			result = types.NewTypeParam(types.NewTypeName(token.NoPos, pkg(1), arg(2), nil), constraint)
		case "setconstraint":
			bound := m.typ()
			param := m.typ().(*types.TypeParam)
			param.SetConstraint(bound)
			result = param
		case "settparams":
			tparams := popN[*types.TypeParam](m, num(1))
			t := m.typ()
			switch t := t.(type) {
			case *types.Named:
				t.SetTypeParams(tparams)
			case *types.Alias:
				t.SetTypeParams(tparams)
			}
			result = t
		case "alias":
			result = types.NewAlias(types.NewTypeName(token.NoPos, pkg(1), arg(2), nil), m.typ())
		case "union":
			// union:2:10 is ~A | B.
			list := popN[types.Type](m, num(1))
			terms := make([]*types.Term, len(list))
			for i, t := range list {
				terms[i] = types.NewTerm(parts[2][i] == '1', t)
			}
			result = types.NewUnion(terms)
		case "declare":
			// Without a package Go would declare it in the universe.
			obj := m.object()
			if obj.Pkg() == nil {
				panic("no package")
			}
			obj.Pkg().Scope().Insert(obj)
			result = obj
		case "obj":
			result = declared(m.typ())
		case "typeof":
			result = m.object().Type()
		case "under":
			// A type of no type has no place in another type.
			under := m.typ().Underlying()
			if under == nil {
				panic("no underlying type")
			}
			result = under
		case "keep":
			result = m.pop()
			m.kept[num(1)] = result
		case "load":
			result = m.kept[num(1)]
		case "inst":
			// inst:2:1 is the type below two type arguments with them, by
			// the context 1.
			targs := popN[types.Type](m, num(1))
			inst, err := types.Instantiate(m.ctxts[num(2)], m.typ(), targs, false)
			if err != nil {
				panic(err)
			}
			result = inst
		case "method":
			// method:1 asks the defined type on top for its method 1,
			// which an instance makes then, and leaves the type.
			t := m.typ()
			types.Unalias(t).(*types.Named).Method(num(1))
			result = t
		case "dup":
			result = m.stack[len(m.stack)-1]
		case "pick":
			result = m.stack[len(m.stack)-1-num(1)]
		case "settype":
			// Gives a variable a type after what it is in was made,
			// which is how a type gets inside itself.
			typ := m.typ()
			v := m.pop().(*types.Var)
			setType(unsafe.Pointer(v), typ)
			result = v
		case "swap":
			a, b := m.pop(), m.pop()
			m.stack = append(m.stack, a)
			result = b
		case "roll":
			// roll:2 puts what is on top below the two under it.
			top := m.pop()
			at := len(m.stack) - num(1)
			m.stack = slices.Insert(m.stack, at, top)
			result = m.pop()
		default:
			panic("no word " + word)
		}
		m.stack = append(m.stack, result)
	}
	return m.pop(), m
}

// parent says which scope an object is declared in.
func parent(obj types.Object) string {
	switch scope := obj.Parent(); {
	case scope == nil:
		return "none"
	case scope == types.Universe:
		return "universe"
	case scope == types.Unsafe.Scope():
		return "unsafe"
	case obj.Pkg() != nil && scope == obj.Pkg().Scope():
		return "package"
	}
	return "other"
}

// observations are the words that say what is recorded of a result.
var observations = []string{"text", "more"}

// observe runs a program and returns what is observed of its result. A
// program that panics is recorded as panic.
func observe(what string, program []string) (answer string) {
	defer func() {
		if recover() != nil {
			answer = "panic"
		}
	}()
	top, m := run(program)
	relative := types.RelativeTo(m.pkgs[1])
	switch top := top.(type) {
	case types.Object:
		if what == "text" {
			return types.ObjectString(top, nil) + " | " + types.ObjectString(top, relative)
		}
		answer = fmt.Sprintf("id=%s exported=%t parent=%s", top.Id(), top.Exported(), parent(top))
		switch top := top.(type) {
		case *types.Const:
			answer += " val=" + top.Val().ExactString()
		case *types.PkgName:
			answer += " imported=" + top.Imported().Path()
		case *types.TypeName:
			answer += fmt.Sprintf(" alias=%t", top.IsAlias())
		case *types.Func:
			answer += " full=" + top.FullName()
		case *types.Var:
			answer += fmt.Sprintf(" field=%t embedded=%t", top.IsField(), top.Embedded())
		}
		return answer
	case types.Type:
		if what == "text" {
			return types.TypeString(top, nil) + " | " + types.TypeString(top, relative)
		}
		answer = "under="
		if under := top.Underlying(); under != nil {
			answer += types.TypeString(under, relative)
		} else {
			answer += "<nil>"
		}
		switch top := top.(type) {
		case *types.Named:
			answer += fmt.Sprintf(" methods=%d", top.NumMethods())
			for i := range top.NumMethods() {
				answer += " " + top.Method(i).Name()
			}
		case *types.Struct:
			for i := range top.NumFields() {
				answer += fmt.Sprintf(" %q", top.Tag(i))
			}
		case *types.TypeParam:
			answer += fmt.Sprintf(" index=%d constraint=%s", top.Index(), types.TypeString(top.Constraint(), relative))
		case *types.Alias:
			answer += " unalias=" + types.TypeString(types.Unalias(top), relative)
		case *types.Basic:
			answer += fmt.Sprintf(" kind=%d info=%d name=%s", top.Kind(), top.Info(), top.Name())
		}
		return answer
	}
	return "nil"
}
