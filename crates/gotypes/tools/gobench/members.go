// The cases of member/, mset/ and missing/, as members.rs of examples/bench
// has them.

package main

import (
	"go/token"
	"go/types"

	"rgopls.local/stopwatch"
)

// around is the defined type text over a struct whose one field embeds
// inner, which is the defined type embeds.
func around(pkg *types.Package, text, embeds string, inner types.Type) *types.Named {
	field := types.NewField(token.NoPos, pkg, embeds, inner, true)
	return namedOver(pkg, text, types.NewStruct([]*types.Var{field}, nil))
}

// selecting selects a field or a method, lists the methods of a type and
// asks which method of an interface a type lacks.
func selecting() {
	pkg, _ := declared(nil)
	fields := strukt(pkg)
	defined := named(pkg, "T", plain())
	var outer types.Type = withMethods(pkg, namedOver(pkg, "D0", fields), plain())
	for _, pair := range [][2]string{{"D1", "D0"}, {"D2", "D1"}, {"D3", "D2"}} {
		outer = around(pkg, pair[0], pair[1], outer)
	}
	iface := types.NewInterfaceType(methods(pkg, plain()), nil)
	iface.Complete()
	members := []struct {
		name string
		typ  types.Type
		text string
	}{
		{"member/field", fields, "f7"},
		{"member/method", defined, "m4"},
		{"member/embedded", outer, "f7"},
		{"member/promoted", outer, "m4"},
		{"member/miss", outer, "none"},
	}
	for _, c := range members {
		stopwatch.Report(c.name, func() int {
			_, index, _ := types.LookupFieldOrMethod(c.typ, false, pkg, c.text)
			return len(index)
		})
	}
	sets := []struct {
		name string
		typ  types.Type
	}{{"mset/named", defined}, {"mset/embedded", outer}}
	for _, c := range sets {
		stopwatch.Report(c.name, func() int { return types.NewMethodSet(c.typ).Len() })
	}
	lacking := []struct {
		name string
		typ  types.Type
	}{{"missing/none", defined}, {"missing/promoted", outer}, {"missing/all", fields}}
	for _, c := range lacking {
		stopwatch.Report(c.name, func() int {
			if method, _ := types.MissingMethod(c.typ, iface, true); method != nil {
				return 1
			}
			return 0
		})
	}
}
