// The cases of inst/ about methods, as methods.rs of examples/bench has
// them.

package main

import (
	"go/token"
	"go/types"

	"rgopls.local/stopwatch"
)

// shapes are the methods of the generic type: Get() R, Set(x R) of a
// pointer and Len() int.
var shapes = []struct {
	name    string
	pointer bool
}{{"Get", false}, {"Set", true}, {"Len", false}}

// methodNamed is the function name in pkg: of a pointer receiver when
// pointer, it takes an elem, otherwise it gives one, or an int when it
// is Len. recv is the type the receiver names, if the function is a
// method, and rparam the type parameter of the receiver.
func methodNamed(pkg *types.Package, name string, pointer bool, recv types.Type, rparam *types.TypeParam, elem types.Type) *types.Func {
	gives := elem
	if name == "Len" {
		gives = intType
	}
	var params, results *types.Tuple
	if pointer {
		params = types.NewTuple(param("x", elem))
	} else {
		results = types.NewTuple(param("", gives))
	}
	var receiver *types.Var
	var rparams []*types.TypeParam
	if recv != nil {
		if pointer {
			recv = types.NewPointer(recv)
		}
		receiver = types.NewParam(token.NoPos, nil, "r", recv)
		rparams = []*types.TypeParam{rparam}
	}
	signature := types.NewSignatureType(receiver, rparams, nil, params, results, false)
	return types.NewFunc(token.NoPos, pkg, name, signature)
}

// containerWithMethods is the generic type G[P any] of generics.go with
// the three methods, each declared as the checker declares it: with a
// type parameter R of its own and the receiver G[R] or *G[R].
func containerWithMethods(pkg *types.Package) types.Type {
	generic := container(pkg).(*types.Named)
	for _, shape := range shapes {
		r := types.NewTypeParam(types.NewTypeName(token.NoPos, pkg, "R", nil), anyType)
		itself, err := types.Instantiate(nil, generic, []types.Type{r}, false)
		if err != nil {
			panic(err)
		}
		generic.AddMethod(methodNamed(pkg, shape.name, shape.pointer, itself, r, r))
	}
	return generic
}

// methodsOf asks an instance for each of its methods, and answers how
// many it made.
func methodsOf(typ types.Type) int {
	named := typ.(*types.Named)
	made := 0
	for index := range named.NumMethods() {
		if named.Method(index) != nil {
			made++
		}
	}
	return made
}

// selectingMethods makes the methods of instances, selects one, lists
// them and asks which method of an interface an instance lacks.
func selectingMethods() {
	stopwatch.Report("inst/methods", func() int {
		_, _, work := instances(count, containerWithMethods, methodsOf)
		return work
	})
	pkg, _ := declared(nil)
	orig := containerWithMethods(pkg)
	instance := expanded(types.NewContext(), orig, intType)
	pointer := types.NewPointer(instance)
	var wanted []*types.Func
	for _, shape := range shapes {
		wanted = append(wanted, methodNamed(pkg, shape.name, shape.pointer, nil, nil, intType))
	}
	iface := types.NewInterfaceType(wanted, nil)
	iface.Complete()
	// The first question makes the methods, as it does in a type check.
	if types.NewMethodSet(pointer).Len() != len(shapes) {
		panic("the instance has other methods")
	}
	stopwatch.Report("inst/select", func() int {
		_, index, _ := types.LookupFieldOrMethod(pointer, false, pkg, "Set")
		return len(index)
	})
	stopwatch.Report("inst/mset", func() int { return types.NewMethodSet(pointer).Len() })
	stopwatch.Report("inst/missing", func() int {
		if method, _ := types.MissingMethod(pointer, iface, true); method != nil {
			return 1
		}
		return 0
	})
}
