package main

import "strings"

var (
	// paramNames are the names of the type parameters of a random
	// generic type: a few, so that constraints name each other, and
	// names that hide the type itself and what the universe declares.
	paramNames = []string{"P", "P", "P", "P", "Q", "Q", "R", "_", "T", "a", "int", "any", "U"}
	// constraints are what a random type parameter is constrained by,
	// when it is no random type: interfaces of every kind, elements
	// that only a constraint has, types that are no interfaces, type
	// parameters, constraints of another package, and what is no type.
	constraints = []string{"any", "any", "any", "any", "comparable", "comparable", "int", "~int", "~int | ~string",
		"int | string", "error", "interface{ m() }", "interface{ ~int; m() }", "interface{ comparable; m() }",
		"interface{ int; string }", "*int", "[]int", "~[]byte | ~string", "T", "U", "A", "interface{ T }",
		"interface{ ~[]P }", "interface{ m() P }", "P", "Q", "~P", "P | int", "[]P", "interface{ P }", "*P", "chan Q",
		"interface{ int | ~int }", "interface{ comparable | int }", "q.C", "q.I", "q.D", "q.Cmp", "interface{ q.C }",
		"q.C | q.N", "~struct{ f P }", "x", "1", "nil", "interface{ *P }", "any | int", "interface{ any | error }",
		"interface{ ~int | ~float64; ~int | ~string }", "map[P]Q", "func(P) Q", "interface{ m(P) Q; comparable }",
		"T[P]", "U[int]", "interface{ U[P] }", "A[Q]", "interface{ m() T[P] }", "T[int] | U[string]", "~[]T[P]", "q.T[P]",
		"interface{ B[P]; comparable }", "V[V[P]]"}
	// subscripted are literals with subscript digits, which Go
	// strips from a message unless bytes that are no UTF-8 make the
	// stripped one longer.
	subscripted = []string{`"a₁"`, "\"\xff₂\"", "\"\xff\xff₀\"", "`₃\xff`", `'₁'`, "'\xff₁'", `'₁₂'`, `"₄₅" + "\xff"`, "\"\xff\xff\xff₆₇\""}
	// genericDecls are declarations that use the constraints and the
	// generic types of a package that a record may bring, for a
	// random file to hold some of.
	genericDecls = []string{
		"type GenC[P q.C] struct{ f P }",
		"type EmbC interface{ q.C }",
		"type EmbD interface {\n\tq.D\n\tm()\n}",
		"type DefC q.C",
		"type AliasC = q.C",
		"type AliasJ = q.J",
		"type DefJ q.J",
		"var _ q.C",
		"var _ interface{ q.J }",
		"type GenU[P q.Cmp, Q q.I] map[P]Q",
		"type GenN[P interface{ q.C | q.N }] int",
		"var _ q.T",
		"type AliasT = q.T",
		"type DefA q.A",
		"var _ q.U[int, string]",
		"type GenT[P any] q.T",
		"func (q.T) gen() {}",
		"var _ = q.T{}.A",
		"type EmbT struct{ q.T }",
		"type DotC interface{ C }",
		"type DotG[P D] map[P]T",
		"var _ q.T[int]",
		"var _ = q.T[string]{A: \"a\"}.A",
		"type InstT = q.T[int]",
		"type DefU q.U[int, q.N]",
		"var _ q.Pub[q.N]",
		"var _ q.Pub[int]",
		"type GenI[P any] struct{ f q.T[P] }",
		"var _ q.Fn[int] = nil",
		"func (q.T[int]) inst() {}",
		"type EmbI struct{ q.T[string] }",
		"var _ = EmbI{}.A + EmbI{}.b",
		"type RecI struct{ f q.T[RecI] }",
		"type LoopI[P any] struct{ f *q.T[LoopI[*P]] }",
		"var _ q.U[q.T[int], q.Fn[q.N]]",
		"func (InstT) alias() {}",
	}
	// depHeaders are the build lines of a file of a package that a
	// record brings. Any of them gives the file go1.21 at least, which
	// constraints need, whatever the version of the record is, and
	// the one of go1.23 allows generic aliases.
	depHeaders = []string{"//go:build go1.18\n\n", "//go:build go1.18\n\n", "//go:build go1.18\n\n", "//go:build go1.17\n\n",
		"//go:build go1.23\n\n", "//go:build go1.9\n\n"}
)

// depGeneric is a package q with constraints and generic types, under
// the names that the other packages q have.
const depGeneric = `package q

type C interface{ ~int | ~string }

type D interface{ comparable }

type I interface{ M() int }

type J = C

type Cmp interface {
	comparable
	M() int
}

type T[P any] struct {
	A P
	b string
}

func (T) v() {}

type U[P C, Q any] map[P]Q

type N int

func (N) M() int { return 0 }

type E = N

type A[P any] = []P

type Pub[P I] struct{ A, B P }

type Fn[P any] func(P) P

var V N
var W struct{ A int8 }
var X *N

const K N = 3
const S = "s"

func F(x int) (int, error) { return x, nil }
`

// tparams is a type parameter list of count type parameters, or of
// one to six for a count of 0. The types written until the
// declaration ends name its type parameters too.
func (g *generator) tparams(count int) string {
	var fields []string
	groups := 1 + g.random.IntN(5)/2
	for left := count; len(fields) < groups || left > 0; {
		names := []string{pick(g, paramNames)}
		if left != 1 && g.chance(4) {
			names = append(names, pick(g, paramNames))
		}
		left -= len(names)
		g.tnames = append(g.tnames, names...)
		bound := pick(g, constraints)
		if g.chance(4) {
			bound = g.typ(g.random.IntN(2))
		}
		fields = append(fields, strings.Join(names, ", ")+" "+bound)
		if count > 0 && left <= 0 {
			break
		}
	}
	out := "[" + strings.Join(fields, ", ")
	if g.chance(8) {
		out += ","
	}
	return out + "]"
}

// declaring is the name of a type declaration with the type
// parameters that a package with generic types has chosen for it,
// and now and then, in any package, with others or none. Who writes
// the type after it forgets them then (g.tnames).
func (g *generator) declaring(name string) string {
	if count := g.arity[name]; count > 0 && !g.chance(8) {
		return name + g.tparams(count)
	}
	if !(g.generics && g.chance(8)) && !g.chance(40) {
		return name
	}
	return name + g.tparams(0)
}
