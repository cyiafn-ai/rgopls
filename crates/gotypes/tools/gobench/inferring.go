// The cases of infer/, as inferring.rs of examples/bench has them.

package main

import (
	"go/ast"
	"go/constant"
	"go/token"
	"go/types"
	_ "unsafe"

	"rgopls.local/stopwatch"
)

// The checker's inference is not exported: nothing else of Go's API
// infers the type arguments of a call from the types of its arguments.
//
//go:linkname infer go/types.(*Checker).infer
func infer(check *types.Checker, posn positioner, tparams []*types.TypeParam, targs []types.Type, params *types.Tuple,
	args []*operand, reverse bool, err *failure) []types.Type

// A positioner is the positioner of go/types.
type positioner interface{ Pos() token.Pos }

// nowhere is the position of the call that is inferred for.
type nowhere struct{}

func (nowhere) Pos() token.Pos { return token.NoPos }

// An operand is the operand of go/types, field by field.
type operand struct {
	mode byte
	expr ast.Expr
	typ  types.Type
	val  constant.Value
	id   int
}

// A failure is the error_ of go/types, field by field.
type failure struct {
	check *types.Checker
	desc  []struct {
		posn positioner
		msg  string
	}
	code int
	soft bool
}

// The modes of an operand: a constant and a value.
const (
	modeConstant = 4
	modeValue    = 7
)

// value is an argument of the type typ.
func value(typ types.Type) *operand {
	return &operand{mode: modeValue, expr: ast.NewIdent("x"), typ: typ}
}

// untyped is an argument that is an untyped constant.
func untyped(kind types.BasicKind, val constant.Value) *operand {
	return &operand{mode: modeConstant, expr: ast.NewIdent("c"), typ: types.Typ[kind], val: val}
}

// A call is the type parameters of a function, the type arguments that
// are given, and the parameters with their arguments.
type call struct {
	name    string
	tparams []*types.TypeParam
	targs   []types.Type
	params  []types.Type
	args    []*operand
}

// inferring infers the type arguments of a call and prints how many
// there are, which is none for the last case.
func inferring() {
	pkg, _ := declared(nil)
	p := typeParam(pkg)
	q := types.NewTypeParam(types.NewTypeName(token.NoPos, pkg, "Q", nil), anyType)
	stringType := types.Typ[types.String]
	ints := types.NewSlice(intType)
	elem := types.NewTypeParam(types.NewTypeName(token.NoPos, pkg, "E", nil), anyType)
	union := types.NewUnion([]*types.Term{types.NewTerm(true, types.NewSlice(elem))})
	slice := types.NewTypeParam(types.NewTypeName(token.NoPos, pkg, "S", nil), union)
	wanted := types.NewInterfaceType(methods(pkg, plain()), nil)
	wanted.Complete()
	withMethods := types.NewTypeParam(types.NewTypeName(token.NoPos, pkg, "M", nil), wanted)
	one, half := constant.MakeInt64(1), constant.MakeFloat64(0.5)
	both := []*types.TypeParam{p, q}
	calls := []call{
		{"infer/slice", both[:1], nil, []types.Type{types.NewSlice(p)}, []*operand{value(ints)}},
		{"infer/two", both, nil, []types.Type{p, types.NewSlice(q)}, []*operand{value(intType), value(types.NewSlice(stringType))}},
		{"infer/core", []*types.TypeParam{slice, elem}, nil, []types.Type{slice}, []*operand{value(ints)}},
		{"infer/untyped", both[:1], nil, []types.Type{p, p}, []*operand{untyped(types.UntypedInt, one), untyped(types.UntypedFloat, half)}},
		{"infer/given", both, []types.Type{intType}, []types.Type{p, q}, []*operand{value(intType), value(stringType)}},
		{"infer/methods", []*types.TypeParam{withMethods}, nil, []types.Type{withMethods}, []*operand{value(named(pkg, "T", plain()))}},
		{"infer/fails", both[:1], nil, []types.Type{types.NewSlice(p)}, []*operand{value(intType)}},
	}
	check := types.NewChecker(&types.Config{}, token.NewFileSet(), pkg, nil)
	for _, c := range calls {
		vars := make([]*types.Var, len(c.params))
		for at, typ := range c.params {
			vars[at] = param("", typ)
		}
		params := types.NewTuple(vars...)
		stopwatch.Report(c.name, func() int {
			return len(infer(check, nowhere{}, c.tparams, c.targs, params, c.args, false, &failure{check: check}))
		})
	}
}
