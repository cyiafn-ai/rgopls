// The cases of impl/, assert/, valid/ and core/, as implementing.rs of
// examples/bench has them.

package main

import (
	"go/token"
	"go/types"
	"unsafe"

	"rgopls.local/stopwatch"
)

// commonUnder is not exported: nothing else of Go's API answers what
// core/union asks.
//
//go:linkname commonUnder go/types.commonUnder
func commonUnder(t types.Type, cond func(t, u types.Type) unsafe.Pointer) (types.Type, unsafe.Pointer)

var comparableType = types.Universe.Lookup("comparable").Type()

// bounded is the generic type H[P comparable] over a struct of a P and
// seven int.
func bounded(pkg *types.Package) types.Type {
	h := types.NewNamed(types.NewTypeName(token.NoPos, pkg, "H", nil), nil, nil)
	p := types.NewTypeParam(types.NewTypeName(token.NoPos, pkg, "P", nil), comparableType)
	h.SetTypeParams([]*types.TypeParam{p})
	h.SetUnderlying(record(pkg, [8]types.Type{p, intType, intType, intType, intType, intType, intType, intType}))
	return h
}

// validated is how many of count instances of H, each with an array
// type of its own for P, are made when the type argument is checked.
func validated(count int) int {
	pkg, _ := declared(nil)
	orig := bounded(pkg)
	ctxt := types.NewContext()
	made := 0
	for at := range count {
		targs := []types.Type{types.NewArray(intType, int64(at))}
		if _, err := types.Instantiate(ctxt, orig, targs, true); err == nil {
			made++
		}
	}
	return made
}

// underAnyOf is an interface of the types under each of basics.
func underAnyOf(basics ...types.BasicKind) *types.Interface {
	terms := make([]*types.Term, len(basics))
	for at, basic := range basics {
		terms[at] = types.NewTerm(true, types.Typ[basic])
	}
	iface := types.NewInterfaceType(nil, []types.Type{types.NewUnion(terms)})
	iface.Complete()
	return iface
}

// slices is a type parameter whose type set is ~[]int | S, where S is
// a defined type over []int.
func slices(pkg *types.Package) *types.TypeParam {
	slice := types.NewSlice(intType)
	defined := namedOver(pkg, "S", slice)
	union := types.NewUnion([]*types.Term{types.NewTerm(true, slice), types.NewTerm(false, defined)})
	bound := types.NewInterfaceType(nil, []types.Type{union})
	bound.Complete()
	return types.NewTypeParam(types.NewTypeName(token.NoPos, pkg, "E", nil), bound)
}

// implementing asks whether a type implements an interface or
// satisfies a constraint, makes checked instances and finds the
// underlying type that a type set shares.
func implementing() {
	pkg, _ := declared(nil)
	typ := named(pkg, "T", plain())
	five := methods(pkg, plain())
	wanted := types.NewInterfaceType(five, nil)
	wanted.Complete()
	six := append(methods(pkg, plain()), types.NewFunc(token.NoPos, pkg, "m5", plain()))
	more := types.NewInterfaceType(six, nil)
	more.Complete()
	numbers := underAnyOf(types.Int, types.String, types.Float64)
	float := namedOver(pkg, "F", types.Typ[types.Float64])
	fields := strukt(pkg)
	comparable := comparableType.Underlying().(*types.Interface)
	shared := slices(pkg)
	stopwatch.Report("impl/methods", func() int { return one(types.Implements(typ, wanted)) })
	stopwatch.Report("impl/lacks", func() int { return one(types.Implements(typ, more)) })
	stopwatch.Report("impl/terms", func() int { return one(types.Satisfies(float, numbers)) })
	stopwatch.Report("impl/comparable", func() int { return one(types.Satisfies(fields, comparable)) })
	stopwatch.Report("assert/to", func() int { return one(types.AssertableTo(wanted, typ)) })
	stopwatch.Report("core/union", func() int {
		_, err := commonUnder(shared, nil)
		return one(err == nil)
	})
	stopwatch.Report("valid/make", func() int { return validated(count) })
}
