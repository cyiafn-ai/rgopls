// The cases of inst/ and held/instance, as generics.rs of examples/bench
// has them.

package main

import (
	"go/token"
	"go/types"

	"rgopls.local/stopwatch"
)

var anyType = types.Universe.Lookup("any").Type()

// typeParam is a type parameter P any.
func typeParam(pkg *types.Package) *types.TypeParam {
	return types.NewTypeParam(types.NewTypeName(token.NoPos, pkg, "P", nil), anyType)
}

// container is the generic type G[P any] over a struct of eight fields: a
// P, a []P, a map[string]P, a *G[P] and four int.
func container(pkg *types.Package) types.Type {
	g := types.NewNamed(types.NewTypeName(token.NoPos, pkg, "G", nil), nil, nil)
	p := typeParam(pkg)
	g.SetTypeParams([]*types.TypeParam{p})
	itself, err := types.Instantiate(nil, g, []types.Type{p}, false)
	if err != nil {
		panic(err)
	}
	g.SetUnderlying(record(pkg, [8]types.Type{p, types.NewSlice(p), types.NewMap(types.Typ[types.String], p),
		types.NewPointer(itself), intType, intType, intType, intType}))
	return g
}

// function is the generic function type func[P any](a P, b []P) P.
func function(pkg *types.Package) types.Type {
	p := typeParam(pkg)
	params := types.NewTuple(param("a", p), param("b", types.NewSlice(p)))
	return types.NewSignatureType(nil, nil, []*types.TypeParam{p}, params, types.NewTuple(param("", p)), false)
}

// expanded is the instance of orig with targ in ctxt, with its
// underlying type.
func expanded(ctxt *types.Context, orig, targ types.Type) types.Type {
	made, err := types.Instantiate(ctxt, orig, []types.Type{targ}, false)
	if err != nil {
		panic(err)
	}
	made.Underlying()
	return made
}

// instances is count instances of the generic type orig makes, each
// with a type argument of its own in one context and each asked what
// asked asks, with the context and how much the instances answered.
func instances(count int, orig func(*types.Package) types.Type, asked func(types.Type) int) ([]types.Type, *types.Context, int) {
	pkg, _ := declared(nil)
	generic := orig(pkg)
	ctxt := types.NewContext()
	made := make([]types.Type, count)
	work := 0
	for at := range made {
		made[at] = expanded(ctxt, generic, types.NewArray(intType, int64(at)))
		work += asked(made[at])
	}
	return made, ctxt, work
}

// made is what an instance that is only made is asked: nothing more.
func made(types.Type) int { return 1 }

// instantiating makes an instance, finds one again, compares two and
// writes one.
func instantiating() {
	stopwatch.Report("inst/make", func() int {
		_, _, work := instances(count, container, made)
		return work
	})
	stopwatch.Report("inst/func", func() int {
		_, _, work := instances(count, function, made)
		return work
	})
	pkg, _ := declared(nil)
	orig := container(pkg)
	ctxt := types.NewContext()
	first := expanded(ctxt, orig, intType)
	second := expanded(types.NewContext(), orig, intType)
	stopwatch.Report("inst/found", func() int {
		again, _ := types.Instantiate(ctxt, orig, []types.Type{intType}, false)
		return one(again == first)
	})
	stopwatch.Report("inst/identical", func() int { return one(types.Identical(first, second)) })
	stopwatch.Report("inst/text", func() int { return len(types.TypeString(first, nil)) })
}
