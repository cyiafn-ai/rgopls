// The cases of unify/, as unifying.rs of examples/bench has them.

package main

import (
	"go/token"
	"go/types"
	"unsafe"

	"rgopls.local/stopwatch"
)

// The unifier is not exported: nothing else of Go's API answers what
// the cases of unify/ ask.
//
//go:linkname newUnifier go/types.newUnifier
func newUnifier(check *types.Checker, tparams []*types.TypeParam, targs []types.Type, interfaces bool) unsafe.Pointer

//go:linkname unify go/types.(*unifier).unify
func unify(u unsafe.Pointer, x, y types.Type, mode uint) bool

// assign is the mode in which the type of a parameter is unified with
// the type of an argument.
const assign = 1

// functionOf is func(a first, b []second).
func functionOf(first, second types.Type) types.Type {
	params := types.NewTuple(param("a", first), param("b", types.NewSlice(second)))
	return types.NewSignatureType(nil, nil, nil, params, nil, false)
}

// unifying unifies a parameter type with the type of an argument, with
// a unifier of its own each time.
func unifying() {
	pkg, _ := declared(nil)
	p := typeParam(pkg)
	q := types.NewTypeParam(types.NewTypeName(token.NoPos, pkg, "Q", nil), anyType)
	tparams := []*types.TypeParam{p, q}
	stringType := types.Typ[types.String]
	slice, ints := types.NewSlice(p), types.NewSlice(intType)
	generic := container(pkg)
	instance := func(targ types.Type) types.Type {
		made, err := types.Instantiate(nil, generic, []types.Type{targ}, false)
		if err != nil {
			panic(err)
		}
		return made
	}
	wanted := types.NewInterfaceType(methods(pkg, plain()), nil)
	wanted.Complete()
	// The unifier asks the checker to declare a method it finds.
	check := types.NewChecker(&types.Config{}, token.NewFileSet(), pkg, nil)
	pairs := []struct {
		name string
		x, y types.Type
	}{
		{"unify/slice", slice, ints},
		{"unify/func", functionOf(p, q), functionOf(intType, stringType)},
		{"unify/struct", record(pkg, [8]types.Type{p, intType, intType, intType, intType, intType, intType, intType}),
			record(pkg, [8]types.Type{intType, intType, intType, intType, intType, intType, intType, intType})},
		{"unify/named", instance(p), instance(intType)},
		{"unify/under", slice, namedOver(pkg, "S", ints)},
		{"unify/methods", wanted, named(pkg, "T", plain())},
		{"unify/core", slices(pkg), slice},
	}
	for _, pair := range pairs {
		stopwatch.Report(pair.name, func() int {
			return one(unify(newUnifier(check, tparams, nil, true), pair.x, pair.y, assign))
		})
	}
}
