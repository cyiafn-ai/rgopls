package main

import (
	"fmt"
	"go/token"
	"go/types"
	"math/rand/v2"
	"runtime/debug"
	"slices"
	"strings"
	"unsafe"
)

//go:linkname newUnifier go/types.newUnifier
func newUnifier(check *types.Checker, tparams []*types.TypeParam, targs []types.Type, interfaces bool) *unifier

//go:linkname unify go/types.(*unifier).unify
func unify(u *unifier, x, y types.Type, mode uint) bool

//go:linkname unknowns go/types.(*unifier).unknowns
func unknowns(u *unifier) int

// A unifier is the unifier of go/types, field by field.
type unifier struct {
	check      *types.Checker
	handles    map[*types.TypeParam]*types.Type
	depth      int
	interfaces bool
}

var _ = unsafe.Sizeof(unifier{})

// observeUnify runs a program but for its last word, nify:2:1:1:02,
// and returns what a unifier says. The word takes a pair of types for
// each digit after its last colon, which is the mode the pair is
// unified in (1 is assign, 2 is exact), one type argument below the
// pairs and two type parameters below that, which the unifier binds.
// The third number says whether interfaces are inferred from. The
// answer is t or f for each pair, and then each type parameter with
// what it stands for and the first type parameter that it shares that
// with, and how many have no type.
func observeUnify(_ string, program []string) (answer string) {
	defer func() {
		if cause := recover(); cause != nil {
			answer = "panic"
			if comparedGeneric(string(debug.Stack())) {
				answer = skipped
			}
			explain(cause)
		}
	}()
	last := len(program) - 1
	parts := strings.Split(program[last], ":")
	top, m := run(program[:last])
	m.stack = append(m.stack, top)
	modes := parts[4]
	pairs := make([]types.Type, 2*len(modes))
	for i := len(pairs) - 1; i >= 0; i-- {
		pairs[i] = m.typ()
	}
	targs := make([]types.Type, number(parts[2]))
	for i := len(targs) - 1; i >= 0; i-- {
		targs[i] = m.typ()
	}
	tparams := popN[*types.TypeParam](m, number(parts[1]))
	check := types.NewChecker(&types.Config{}, token.NewFileSet(), types.NewPackage("checked", "checked"), nil)
	u := newUnifier(check, tparams, targs, parts[3] == "1")
	var out strings.Builder
	for i, mode := range modes {
		if unify(u, pairs[2*i], pairs[2*i+1], uint(mode-'0')) {
			out.WriteByte('t')
		} else {
			out.WriteByte('f')
		}
	}
	for _, tparam := range tparams {
		handle := u.handles[tparam]
		first := slices.IndexFunc(tparams, func(other *types.TypeParam) bool { return u.handles[other] == handle })
		text := "-"
		if *handle != nil {
			text = types.TypeString(*handle, nil)
		}
		fmt.Fprintf(&out, " %s=%s@%d", tparam.Obj().Name(), text, first)
	}
	fmt.Fprint(&out, " ?", unknowns(u))
	return out.String()
}

// pieces are the types that a program of unification names by
// load:N. A program starts with the pieces it loads, in the order of
// their numbers.
var pieces = map[int]string{
	// M over int, S over []int, and W over int with the method M().
	1: "tname:1:M basic:2 named keep:1",
	2: "tname:2:S basic:2 slice named keep:2",
	3: "tname:1:W basic:2 named dup var:1:r sig:0:0:0:1:0:0 func:1:M addmethod keep:3",
	// I is interface{ M() }.
	4: "tname:1:I " + wantsM + " named keep:4",
	// G[E any] is struct{ f E }.
	5: "univ:any tparam:1:E keep:5",
	6: "tname:1:G niltype named load:5 settparams:1 load:5 field:1:f:0 struct:1 setunder keep:6",
	// L[F any] is []F.
	7: "univ:any tparam:1:F keep:7",
	8: "tname:1:L niltype named load:7 settparams:1 load:7 slice setunder keep:8",
	// GI[H any] is interface{ Get() H }.
	9: "univ:any tparam:1:H keep:9",
	// P, Q and R are what a unifier binds.
	10: "univ:any tparam:1:P keep:10",
	11: "univ:any tparam:1:Q keep:11",
	12: "univ:any tparam:1:R keep:12",
	// Type parameters that are not bound: U is ~[]int, V any, and C
	// ~[]P.
	13: "basic:2 slice union:1:1 iface:0:1 tparam:1:U keep:13",
	14: "univ:any tparam:1:V keep:14",
	15: "load:10 slice union:1:1 iface:0:1 tparam:1:C keep:15",
	// J is interface{ M(); N() int }, X over int has both methods, D
	// is chan int, and Y over int has Get() int.
	16: "tname:1:J " + emm + "basic:2 param:1: sig:0:1:0:0:0:0 func:1:N iface:2:0 named keep:16",
	17: "tname:1:X basic:2 named dup var:1:r sig:0:0:0:1:0:0 func:1:M addmethod " +
		"dup var:1:r basic:2 param:1: sig:0:1:0:1:0:0 func:1:N addmethod keep:17",
	18: "tname:1:D basic:2 chan:0 named keep:18",
	19: "tname:1:GI niltype named load:9 settparams:1 load:9 param:1: sig:0:1:0:0:0:0 func:1:Get iface:1:0 setunder keep:19",
	20: "tname:1:Y basic:2 named dup var:1:r basic:2 param:1: sig:0:1:0:1:0:0 func:1:Get addmethod keep:20",
	// K over int has the method M() of its pointer.
	21: "tname:1:K basic:2 named dup pointer var:1:r sig:0:0:0:1:0:0 func:1:M addmethod keep:21",
}

// needs are the pieces that a piece is made of.
var needs = map[int][]int{6: {5}, 8: {7}, 19: {9}, 15: {10}}

// withPieces puts the pieces that a program loads in front of it.
func withPieces(program []string) []string {
	wanted := map[int]bool{}
	for _, word := range program {
		if kept, found := strings.CutPrefix(word, "load:"); found {
			wanted[number(kept)] = true
			for _, need := range needs[number(kept)] {
				wanted[need] = true
			}
		}
	}
	var out []string
	for kept := 1; kept <= len(pieces); kept++ {
		if wanted[kept] {
			out = append(out, strings.Fields(pieces[kept])...)
		}
	}
	return append(out, program...)
}

// uni is a program of unification: last is what follows nify: in its
// last word, and types are the type arguments and then the two types
// of each pair. The type parameters are P, Q and R, as many as last
// asks for.
func uni(last string, types ...string) []string {
	return uniAfter("", last, types...)
}

// uniAfter is a program of unification that runs the words of setup
// first, which may leave on the stack what they like.
func uniAfter(setup, last string, types ...string) []string {
	return programAfter("nify:", setup, last, types...)
}

// programAfter is a program that runs the words of setup, loads as
// many of P, Q and R as the first digit of last says, makes types and
// ends in the word that asks and last.
func programAfter(asks, setup, last string, types ...string) []string {
	program := strings.Fields(setup)
	for bound := range number(last[:1]) {
		program = append(program, fmt.Sprint("load:", 10+bound))
	}
	program = append(program, strings.Fields(strings.Join(types, " "))...)
	return withPieces(append(program, asks+last))
}

const (
	intP    = "load:10"
	intQ    = "load:11"
	intR    = "load:12"
	getsInt = "param:1: sig:0:1:0:0:0:0 func:1:Get iface:1:0"
	// pointers48 is 48 pointers, to one more pointer and to a type.
	pointers48 = "pointer pointer pointer pointer pointer pointer pointer pointer pointer pointer pointer pointer " +
		"pointer pointer pointer pointer pointer pointer pointer pointer pointer pointer pointer pointer " +
		"pointer pointer pointer pointer pointer pointer pointer pointer pointer pointer pointer pointer " +
		"pointer pointer pointer pointer pointer pointer pointer pointer pointer pointer pointer pointer"
)

// sixtyFields is a struct of 60 fields, each a slice of elem.
func sixtyFields(elem string) string {
	var words strings.Builder
	for field := range 60 {
		fmt.Fprintf(&words, "%s slice field:1:f%d:0 ", elem, field)
	}
	return words.String() + "struct:60"
}

// writtenUnify are the programs of unification written by hand.
func writtenUnify() [][]string {
	return [][]string{
		// A type parameter takes the type it is held against, either
		// way round and in every mode.
		uni("1:0:1:1", intP, "basic:2"), uni("1:0:1:1", "basic:2", intP), uni("1:0:1:0", intP, "basic:2"),
		uni("1:0:1:2", intP, "basic:2"), uni("1:0:1:3", intP, "basic:2"), uni("1:0:0:1", intP, "basic:2"),
		uni("1:0:1:1", intP, intP), uni("1:0:1:11", intP, "basic:2", intP, "basic:17"),
		uni("1:0:1:11", intP, "basic:2", intP, "basic:2"), uni("1:0:1:11", intP, "basic:2", "basic:2", intP),
		// What is given is kept.
		uni("1:1:1:1", "basic:2", intP, "basic:2"), uni("1:1:1:1", "basic:2", intP, "basic:17"),
		uni("2:1:1:1", "basic:2", intQ, "basic:17"), uni("2:2:1:1", "basic:2", "basic:17", intP, intQ),
		uni("2:2:1:1", "basic:2", "basic:2", intP, intQ), uni("2:1:1:1", "niltype", intP, "basic:17"),
		uni("2:2:1:1", "niltype", "basic:2", intP, intQ), uni("2:2:1:1", "basic:2", "niltype", intP, intQ),
		// Two type parameters share what they stand for.
		uni("2:0:1:1", intP, intQ), uni("2:0:1:11", intP, intQ, intP, "basic:2"),
		uni("2:0:1:11", intP, intQ, intQ, "basic:2"), uni("2:0:1:11", intP, "basic:2", intP, intQ),
		uni("2:0:1:11", intQ, "basic:2", intP, intQ), uni("2:0:1:111", intP, "basic:2", intQ, "basic:17", intP, intQ),
		uni("2:0:1:111", intP, "basic:2", intQ, "basic:2", intP, intQ),
		uni("3:0:1:111", intP, intQ, intQ, intR, intR, "basic:2"),
		uni("3:0:1:111", intP, intQ, intR, "basic:2", intQ, intR),
		uni("3:0:1:1111", intP, intQ, intR, "basic:2", intP, "basic:17", intQ, intR),
		uni("3:0:1:11", intP, intQ, intR, intP), uni("3:0:1:111", intP, intQ, intR, intQ, intP, "basic:2"),
		uni("3:0:1:1111", intP, intQ, intP, intR, intQ, "basic:2", intR, "basic:17"),
		// The kinds of type, with a type parameter inside.
		uni("1:0:1:1", intP+" slice", "basic:2 slice"), uni("1:0:1:1", intP+" pointer", "basic:2 pointer"),
		uni("1:0:1:1", intP+" array:3", "basic:2 array:3"), uni("1:0:1:1", intP+" array:3", "basic:2 array:4"),
		uni("1:0:1:1", intP+" array:-1", "basic:2 array:4"), uni("1:0:1:1", intP+" array:4", "basic:2 array:-1"),
		uni("2:0:1:1", intP+" "+intQ+" map", "basic:17 basic:2 map"),
		uni("2:0:1:1", intP+" "+intQ+" map", "basic:2 slice"),
		uni("1:0:1:1", intP+" "+intP+" map", "basic:17 basic:2 map"),
		uni("1:0:1:1", intP+" basic:2 map", "basic:17 basic:17 map"),
		uni("1:0:1:1", intP+" slice", "basic:2 pointer"), uni("1:0:1:1", "basic:2", "basic:17"),
		uni("1:0:1:1", "univ:byte", "basic:8"), uni("1:0:1:1", "basic:2 slice", "basic:2 slice"),
		// A channel takes any direction, but not inside another type
		// of an assignment, and not where the types are to be the
		// same.
		uni("1:0:1:1", intP+" chan:0", "basic:2 chan:2"), uni("1:0:1:0", intP+" chan:1", "basic:2 chan:2"),
		uni("1:0:1:2", intP+" chan:0", "basic:2 chan:2"), uni("1:0:1:2", intP+" chan:2", "basic:2 chan:2"),
		uni("1:0:1:1", intP+" chan:0 slice", "basic:2 chan:2 slice"),
		uni("1:0:1:0", intP+" chan:0 slice", "basic:2 chan:2 slice"),
		uni("1:0:1:3", intP+" chan:0", "basic:2 chan:2"),
		// Structs: the fields, their names, tags and packages.
		uni("1:0:1:1", intP+" field:1:x:0 struct:1", "basic:2 field:1:x:0 struct:1"),
		uni("1:0:1:1", intP+" field:1:x:0 struct:1", "basic:2 field:1:y:0 struct:1"),
		uni("1:0:1:1", intP+" field:1:x:0 struct:1", "basic:2 field:2:x:0 struct:1"),
		uni("1:0:1:1", intP+" field:1:X:0 struct:1", "basic:2 field:2:X:0 struct:1"),
		uni("1:0:1:1", intP+" field:1:x:0 struct:1:a", "basic:2 field:1:x:0 struct:1:b"),
		uni("1:0:1:1", intP+" field:1:x:0 struct:1:a", "basic:2 field:1:x:0 struct:1:a"),
		uni("1:0:1:1", intP+" field:1:x:0 struct:1:a", "basic:2 field:1:x:0 struct:1"),
		uni("1:0:1:1", "load:1 field:1:M:1 struct:1", "load:1 field:1:M:0 struct:1"),
		uni("1:0:1:1", intP+" field:1:x:0 struct:1", "basic:2 field:1:x:0 basic:2 field:1:y:0 struct:2"),
		uni("2:0:1:1", intP+" field:1:x:0 "+intQ+" field:1:y:0 struct:2", "basic:2 field:1:x:0 basic:17 field:1:y:0 struct:2"),
		uni("2:0:1:1", intP+" field:1:x:0 "+intQ+" field:1:y:0 struct:2", "basic:2 field:1:x:0 basic:17 field:1:z:0 struct:2"),
		uni("1:0:1:1", intP+" chan:0 field:1:x:0 struct:1", "basic:2 chan:2 field:1:x:0 struct:1"),
		uni("1:0:1:1", "niltype field:1:x:0 struct:1", "niltype field:1:x:0 struct:1"),
		uni("1:0:1:1", "niltype field:1:x:0 struct:1", "basic:2 field:1:x:0 struct:1"),
		uni("1:0:0:1", "niltype field:1:x:0 struct:1", "basic:2 field:1:x:0 struct:1"),
		uni("1:0:0:2", "basic:2 field:1:x:0 struct:1", "niltype field:1:x:0 struct:1"),
		uni("1:0:1:2", "basic:2 field:1:x:0 struct:1", "niltype field:1:x:0 struct:1"),
		uni("1:0:1:1", intP+" field:1:x:0 struct:1", "niltype field:1:x:0 struct:1"),
		// Function types: parameters, results, the last parameter, and
		// type parameters of their own, which do not count.
		uni("2:0:1:1", intP+" param:1:a "+intQ+" param:1: sig:1:1:0:0:0:0", "basic:2 param:1:b basic:17 param:1: sig:1:1:0:0:0:0"),
		uni("1:0:1:1", intP+" param:1:a sig:1:0:0:0:0:0", "basic:2 param:1:a basic:2 param:1:b sig:2:0:0:0:0:0"),
		uni("1:0:1:1", intP+" param:1:a sig:1:0:0:0:0:0", "basic:2 param:1:a sig:0:1:0:0:0:0"),
		uni("1:0:1:1", intP+" slice param:1:a sig:1:0:1:0:0:0", "basic:2 slice param:1:a sig:1:0:0:0:0:0"),
		uni("1:0:1:1", intP+" slice param:1:a sig:1:0:1:0:0:0", "basic:2 slice param:1:a sig:1:0:1:0:0:0"),
		uni("1:0:1:1", "sig:0:0:0:0:0:0", "sig:0:0:0:0:0:0"), uni("1:0:1:1", "sig:0:0:0:0:0:0", intP+" param:1:a sig:1:0:0:0:0:0"),
		uni("1:0:1:1", intP+" chan:0 param:1:a sig:1:0:0:0:0:0", "basic:2 chan:2 param:1:a sig:1:0:0:0:0:0"),
		uni("1:0:1:1", intP+" param:1:a sig:1:0:0:0:0:0", "univ:any tparam:1:T basic:2 param:1:a sig:1:0:0:0:0:1"),
		uni("1:0:1:1", "niltype param:1:a sig:1:0:0:0:0:0", "niltype param:1:a sig:1:0:0:0:0:0"),
		uni("1:0:1:2", "niltype param:1:a sig:1:0:0:0:0:0", "basic:2 param:1:a sig:1:0:0:0:0:0"),
		uni("1:0:1:2", intP+" param:1:a sig:1:0:0:0:0:0", "niltype param:1:a sig:1:0:0:0:0:0"),
		uni("2:0:1:1", intP+" var:1:a "+intQ+" var:1:b tuple:2", "basic:2 var:1:a basic:17 var:1:b tuple:2"),
		uni("2:0:1:1", intP+" var:1:a "+intQ+" var:1:b tuple:2", "basic:2 var:1:a tuple:1"),
		uni("1:0:1:1", intP+" chan:0 var:1:a tuple:1", "basic:2 chan:2 var:1:a tuple:1"),
		uni("1:0:1:2", intP+" chan:0 var:1:a tuple:1", "basic:2 chan:2 var:1:a tuple:1"),
		// A defined type: an instance against an instance, and against
		// what is no instance of the same type.
		uni("1:0:1:1", "load:6 "+intP+" inst:1:0", "load:6 basic:2 inst:1:0"),
		uni("1:0:1:1", "load:6 "+intP+" inst:1:0", "load:8 basic:2 inst:1:0"),
		uni("1:0:1:1", "load:6 "+intP+" inst:1:0", "load:6"), uni("1:0:1:1", "load:6", "load:6 basic:2 inst:1:0"),
		uni("1:0:1:1", "load:1", "load:1"), uni("1:0:1:1", "load:1", "load:3"), uni("1:0:1:1", "load:1", "basic:2"),
		uni("1:0:1:2", "load:6 "+intP+" inst:1:0", "load:6 basic:2 inst:1:0"),
		uni("1:0:1:1", "load:6 "+intP+" chan:0 inst:1:0", "load:6 basic:2 chan:2 inst:1:0"),
		uni("1:0:1:0", "load:6 "+intP+" chan:0 inst:1:0", "load:6 basic:2 chan:2 inst:1:0"),
		uni("1:0:1:2", "load:6 "+intP+" chan:0 inst:1:0", "load:6 basic:2 chan:2 inst:1:0"),
		uni("1:0:1:1", "load:6 load:6 "+intP+" inst:1:0 inst:1:0", "load:6 load:6 basic:2 inst:1:0 inst:1:0"),
		uni("1:0:1:1", "load:6 "+intP+" inst:1:1 "+intP+" inst:1:0", "load:6 basic:2 inst:1:1 basic:2 inst:1:0"),
		uni("1:0:1:1", "load:6 "+intP+" inst:1:1 "+intP+" inst:1:0", "load:6 basic:17 inst:1:1 basic:2 inst:1:0"),
		// A defined type against a type that is written out: the
		// underlying type, unless the types are to be the same.
		uni("1:0:1:1", intP+" slice", "load:2"), uni("1:0:1:1", "load:2", intP+" slice"),
		uni("1:0:1:0", intP+" slice", "load:2"), uni("1:0:1:2", intP+" slice", "load:2"),
		uni("1:0:1:3", intP+" slice", "load:2"), uni("1:0:0:1", intP+" slice", "load:2"),
		uni("1:0:1:1", intP+" slice", "load:2 alias:1:A"), uni("1:0:1:1", intP+" slice alias:1:A", "load:2"),
		uni("1:0:1:1", intP+" field:1:f:0 struct:1", "load:6 basic:2 inst:1:0"),
		uni("1:0:1:1", "load:6 basic:2 inst:1:0", intP+" field:1:f:0 struct:1"),
		uni("1:0:1:1", intP+" slice slice", "load:2 slice"), uni("1:0:1:1", "basic:2", "load:1"),
		uni("1:0:1:1", "basic:2 slice", "tname:1:T niltype named"), uni("1:0:0:1", "basic:2 slice", "tname:1:T niltype named"),
		uni("1:0:0:1", "niltype", "tname:1:T niltype named"), uni("1:0:1:1", "niltype", "tname:1:T niltype named"),
		uni("1:0:0:2", "niltype", "tname:1:T niltype named"), uni("1:0:0:1", "tname:1:T niltype named", "niltype"),
		// A type parameter that has a type is held against the next
		// one: a defined type is kept, and a channel with a direction.
		uni("1:0:1:11", intP, "basic:2 slice", intP, "load:2"), uni("1:0:1:11", intP, "load:2", intP, "basic:2 slice"),
		uni("1:0:1:22", intP, "basic:2 slice", intP, "load:2"), uni("1:0:1:10", intP, "basic:2 slice", intP, "load:2"),
		uni("1:0:1:12", intP, "basic:2 slice", intP, "load:2"), uni("1:0:1:13", intP, "basic:2 slice", intP, "load:2"),
		uni("1:0:1:11", intP, "basic:2 chan:0", intP, "basic:2 chan:2"),
		uni("1:0:1:11", intP, "basic:2 chan:2", intP, "basic:2 chan:0"),
		uni("1:0:1:11", intP, "basic:2 chan:1", intP, "basic:2 chan:2"),
		uni("1:0:1:11", intP, "basic:2 chan:0", intP, "load:18"), uni("1:0:1:11", intP, "load:18", intP, "basic:2 chan:2"),
		uni("1:0:1:12", intP, "basic:2 chan:0", intP, "basic:2 chan:2"),
		uni("1:0:1:11", intP, "basic:2 chan:0", intP, "basic:2 chan:0"),
		uni("1:0:1:11", intP, "basic:2", intP, "load:1"), uni("1:0:1:11", intP, "load:1", intP, "load:3"),
		uni("1:0:1:11", intP, "basic:2 slice", intP, "tname:1:T niltype named"),
		// Interfaces that a type parameter has and gets: two defined
		// ones are to be identical, two others to have as many
		// methods, and an interface and another type do not go
		// together.
		uni("1:0:1:11", intP, "load:4", intP, "load:4"), uni("1:0:1:11", intP, "load:4", intP, "load:16"),
		uni("1:0:1:11", intP, "load:16", intP, "load:4"), uni("1:0:1:11", intP, "load:4", intP, wantsM),
		uni("1:0:1:11", intP, wantsM, intP, "load:4"), uni("1:0:1:11", intP, wantsM, intP, wantsM),
		uni("1:0:1:11", intP, wantsM, intP, "univ:any"), uni("1:0:1:11", intP, "univ:any", intP, wantsM),
		uni("1:0:1:11", intP, "load:16", intP, wantsM), uni("1:0:1:11", intP, "basic:2", intP, "univ:any"),
		uni("1:0:1:11", intP, "univ:any", intP, "basic:2"), uni("1:0:1:11", intP, "load:3", intP, "load:4"),
		uni("1:0:1:11", intP, "load:4", intP, "load:3"), uni("1:0:1:11", intP, "load:3", intP, wantsM),
		uni("1:0:0:11", intP, "load:4", intP, wantsM), uni("1:0:0:11", intP, wantsM, intP, wantsM),
		uni("1:0:1:11", intP, "load:4", intP, "load:4 alias:1:A"),
		uni("1:0:1:11", intP, "load:19 basic:2 inst:1:0", intP, "load:19 basic:2 inst:1:0"),
		uni("1:0:1:11", intP, "load:19 basic:2 inst:1:0", intP, "load:19 basic:17 inst:1:0"),
		// Two interfaces: the one with fewer methods has them all in
		// the other, with the same types.
		uni("1:0:1:1", wantsM, "load:16"), uni("1:0:1:1", "load:16", wantsM), uni("1:0:1:1", "load:4", "load:16"),
		uni("1:0:1:0", "load:4", "load:16"), uni("1:0:1:2", "load:4", "load:16"), uni("1:0:0:1", "load:4", "load:16"),
		uni("1:0:0:1", wantsM, "load:16"), uni("1:0:1:1", wantsM, wantsM), uni("1:0:1:2", wantsM, wantsM),
		uni("1:0:1:2", wantsM, "load:16 under"), uni("1:0:1:1", wantsM, "load:16 under"),
		uni("1:0:0:1", wantsM, "load:16 under"), uni("1:0:0:1", wantsM, wantsM),
		uni("1:0:1:1", intP+" "+getsInt, "basic:2 "+getsInt), uni("1:0:1:2", intP+" "+getsInt, "basic:2 "+getsInt),
		uni("1:0:0:1", intP+" "+getsInt, "basic:2 "+getsInt),
		uni("1:0:1:1", intP+" "+getsInt, emm+"basic:2 param:1: sig:0:1:0:0:0:0 func:1:Get iface:2:0"),
		uni("1:0:1:1", emm+intP+" param:1: sig:0:1:0:0:0:0 func:1:Get iface:2:0", "basic:2 "+getsInt),
		uni("1:0:1:1", intP+" "+getsInt, "basic:2 param:1: sig:0:1:0:0:0:0 func:1:Put iface:1:0"),
		uni("1:0:1:1", intP+" "+getsInt, "basic:2 param:1: sig:0:1:0:0:0:0 func:2:get iface:1:0"),
		uni("1:0:1:1", intP+" param:1: sig:0:1:0:0:0:0 func:1:get iface:1:0", "basic:2 param:1: sig:0:1:0:0:0:0 func:2:get iface:1:0"),
		uni("1:0:1:1", intP+" chan:0 "+getsInt, "basic:2 chan:2 "+getsInt),
		uni("1:0:1:1", wantsM, emm+"univ:comparable iface:1:1"), uni("1:0:1:2", wantsM, emm+"univ:comparable iface:1:1"),
		uni("1:0:1:1", wantsM, emm+"basic:2 union:1:1 iface:1:1"), uni("1:0:1:2", wantsM, emm+"basic:2 union:1:1 iface:1:1"),
		uni("1:0:1:1", emm+"basic:2 union:1:1 iface:1:1", emm+"basic:2 union:1:1 iface:1:1"),
		uni("1:0:1:1", "load:19 "+intP+" inst:1:0", "load:19 basic:2 inst:1:0"),
		uni("1:0:1:1", "load:19 "+intP+" inst:1:0", "basic:2 "+getsInt),
		uni("1:0:1:1", "basic:2 "+getsInt, "load:19 "+intP+" inst:1:0"),
		uni("1:0:0:1", "load:19 "+intP+" inst:1:0", "basic:2 "+getsInt),
		uni("1:0:1:2", "load:19 "+intP+" inst:1:0", "basic:2 "+getsInt),
		uni("1:0:1:1", "univ:any", "univ:error"), uni("1:0:1:1", "univ:any", "univ:comparable"),
		uni("1:0:1:1", "univ:error", "univ:error"),
		// An interface and another type: the type has the methods.
		uni("1:0:1:1", "load:4", "load:3"), uni("1:0:1:1", "load:3", "load:4"), uni("1:0:1:1", "load:16", "load:3"),
		uni("1:0:1:1", "load:16", "load:17"), uni("1:0:1:1", "load:4", "basic:2"), uni("1:0:1:1", "univ:any", "basic:2"),
		uni("1:0:1:1", "basic:2", "univ:any"), uni("1:0:1:2", "load:4", "load:3"), uni("1:0:0:1", "load:4", "load:3"),
		uni("1:0:1:1", wantsM, "load:3"), uni("1:0:1:1", "load:3", wantsM), uni("1:0:0:1", wantsM, "load:3"),
		uni("1:0:1:1", "load:19 "+intP+" inst:1:0", "load:20"), uni("1:0:1:1", "load:20", "load:19 "+intP+" inst:1:0"),
		uni("1:0:1:1", intP+" "+getsInt, "load:20"), uni("1:0:1:1", intP+" "+getsInt, "load:20 pointer"),
		uni("1:0:1:1", intP+" "+getsInt, "load:3"), uni("1:0:1:1", wantsM, "load:21"), uni("1:0:1:1", wantsM, "load:21 pointer"),
		uni("1:0:1:1", wantsM, "sig:0:0:0:0:0:0 field:1:M:0 struct:1"),
		uni("1:0:1:1", wantsM, "load:3 field:1:W:1 struct:1"),
		uni("1:0:1:1", wantsM, "load:3 field:1:W:1 load:17 field:1:X:1 struct:2"),
		uni("1:0:1:1", intP+" "+getsInt, "load:20 field:1:Y:1 struct:1"),
		uni("1:0:1:1", "basic:2 param:1:x sig:1:0:0:0:0:0 func:1:M iface:1:0", "load:3"),
		uni("1:0:1:1", wantsM, "tname:1:T basic:2 named dup var:1:r univ:any tparam:1:T sig:0:0:0:1:0:1 func:1:M addmethod"),
		uni("1:0:1:1", wantsM, "tname:1:T basic:2 named niltype func:1:M addmethod"),
		uni("1:0:1:1", "load:4", "load:4 pointer"), uni("1:0:1:1", "load:4", intP+" slice"),
		// A type parameter that is not bound: the underlying type its
		// type set shares, as in an assignment.
		uni("1:0:1:1", "load:13", intP+" slice"), uni("1:0:1:1", intP+" slice", "load:13"),
		uni("1:0:1:2", "load:13", intP+" slice"), uni("1:0:1:1", "load:14", intP+" slice"),
		uni("1:0:1:1", "load:15", "basic:2 slice"), uni("1:0:1:1", "basic:2 slice", "load:15"),
		uni("1:0:1:2", "load:15", "basic:2 slice"), uni("1:0:1:1", "load:15", "load:2"), uni("1:0:1:2", "load:15", "load:2"),
		uni("1:0:1:1", "load:13", "load:13"), uni("1:0:1:1", "load:13", "load:14"), uni("1:0:1:1", "load:14", "load:13"),
		uni("1:0:1:1", "load:13", "load:15"), uni("1:0:1:1", "load:13", "basic:2 slice"),
		uni("1:0:1:1", "load:13", "load:2"), uni("1:0:1:1", "load:13 alias:1:A", intP+" slice"),
		uni("1:0:1:1", "load:13", "niltype"), uni("1:0:0:1", "load:13", "niltype"), uni("1:0:0:2", "load:13", "niltype"),
		uni("1:0:0:2", "load:14", "niltype"), uni("1:0:1:1", "load:14", "univ:any"), uni("1:0:1:1", intP, "load:13"),
		uni("1:0:1:1", "basic:2 chan:0 basic:2 chan:2 union:2:11 iface:0:1 tparam:1:T", intP+" chan:2"),
		uni("1:0:1:1", "basic:2 chan:0 basic:2 chan:2 union:2:11 iface:0:1 tparam:1:T slice", intP+" chan:2 slice"),
		uni("1:0:1:1", "niltype tparam:1:T", intP+" slice"),
		// No type.
		uni("1:0:1:1", "niltype", "niltype"), uni("1:0:1:1", "niltype", "basic:2"), uni("1:0:1:1", "basic:2", "niltype"),
		uni("1:0:0:1", "niltype", "basic:2"), uni("1:0:0:1", "basic:2", "niltype"), uni("1:0:0:2", "niltype", "basic:2"),
		uni("1:0:1:2", "niltype", "basic:2"), uni("1:0:1:2", "basic:2", "niltype"), uni("1:0:1:1", intP, "niltype"),
		uni("1:0:0:1", "niltype", intP), uni("1:1:0:1", "basic:2", intP, "niltype"), uni("1:0:0:1", "niltype", "load:1"),
		uni("1:0:1:1", "niltype", "load:1"), uni("1:0:0:2", "niltype", "load:1"), uni("1:0:0:2", "load:1", "niltype"),
		uni("1:0:0:1", "niltype", "load:13"), uni("1:0:0:2", "univ:error", "niltype"), uni("1:0:1:2", "univ:error", "niltype"),
		// Aliases are looked through.
		uni("1:0:1:1", intP+" alias:1:A", "basic:2"), uni("1:0:1:1", "basic:2 alias:1:A", intP),
		uni("1:0:1:1", "basic:2 alias:1:A", "basic:2"), uni("1:0:1:1", "load:1 alias:1:A", "load:1"),
		uni("1:0:1:1", intP+" slice alias:1:A", "basic:2 slice alias:1:B"), uni("1:0:1:1", "load:2 alias:1:A", intP+" slice"),
		uni("2:0:1:11", intP+" alias:1:A", intQ+" alias:1:B", intP, "basic:2"),
		uni("1:0:1:1", "load:4 alias:1:A", "load:3 alias:1:B"), uni("1:0:1:1", "load:13 alias:1:A", "load:13"),
		// The same type parameter twice, and none.
		append(withPieces(strings.Fields("load:10 load:10 basic:2 basic:17 load:10 basic:17")), "nify:2:2:1:1"),
		append(withPieces(strings.Fields("load:10 load:10 basic:2 basic:17 load:10 basic:2")), "nify:2:2:1:1"),
		append(withPieces(strings.Fields("load:10 load:10 load:10 basic:2")), "nify:2:0:1:1"),
		uni("0:0:1:1", intP, "basic:2"), uni("0:0:1:1", intP, intP), uni("0:0:1:1", "basic:2", "basic:2"),
		// A union is not unified, and one type is itself.
		uni("1:0:1:1", "basic:2 basic:17 union:2:00", "basic:2 basic:17 union:2:00"),
		uni("1:0:1:1", "basic:2 basic:17 union:2:00 dup", ""), uni("1:0:1:1", "basic:2 basic:17 union:2:00", "basic:2"),
		uni("1:0:1:1", "basic:2", "basic:2 basic:17 union:2:00"),
		// 50 types inside each other are unified and 51 are not.
		uni("1:0:1:1", intP+" pointer "+pointers48, "basic:2 pointer "+pointers48), uni("1:0:1:1", intP+" "+pointers48, "basic:2 "+pointers48),
		uni("1:0:1:1", intP+" pointer pointer "+pointers48, "basic:2 pointer pointer "+pointers48),
		uni("1:0:1:1", "basic:2 pointer pointer "+pointers48+" dup", ""),
		uni("1:0:1:1", intP+" param:1:a sig:1:0:0:0:0:0 "+pointers48, "basic:2 param:1:a sig:1:0:0:0:0:0 "+pointers48),
		uni("1:0:1:1", intP+" pointer param:1:a sig:1:0:0:0:0:0 "+pointers48, "basic:2 pointer param:1:a sig:1:0:0:0:0:0 "+pointers48),
		uni("1:0:1:1", "sig:0:0:0:0:0:0 pointer pointer "+pointers48, "sig:0:0:0:0:0:0 pointer pointer "+pointers48),
		uni("1:0:1:1", intP+" pointer "+pointers48, "basic:2 slice "+pointers48),
		// The depth is that of the types and not the number of them:
		// 60 pairs, and 60 parameters of one function, are unified.
		uni("1:0:0:"+strings.Repeat("1", 60), strings.Repeat(intP+" pointer basic:2 pointer ", 60)),
		uni("1:0:1:1", strings.Repeat(intP+" param:1:a ", 60)+"sig:60:0:0:0:0:0", strings.Repeat("basic:2 param:1:a ", 60)+"sig:60:0:0:0:0:0"),
		uni("1:0:1:2", sixtyFields(intP), sixtyFields("basic:2")),
		// A function type 50 deep without parameters and results.
		uni("0:0:1:1", "sig:0:0:0:0:0:0 pointer "+pointers48, "sig:0:0:0:0:0:0 pointer "+pointers48),
		// A type parameter with a channel takes a channel with a
		// direction behind an alias.
		uni("1:0:1:11", intP, "basic:2 chan:0", intP, "basic:2 chan:2 alias:1:A"),
		// Two defined interfaces with the same methods are not one,
		// and two instances of one from two contexts are.
		uni("1:0:1:00", intP, "load:4", intP, "tname:1:I2 "+wantsM+" named"),
		uni("1:0:1:00", intP, "load:19 basic:2 inst:1:1", intP, "load:19 basic:2 inst:1:2"),
		// A type parameter that stands for one that is not bound
		// keeps it when a defined type follows that is to be the same.
		uni("1:0:0:22", intP, "load:13", intP, "load:2"), uni("1:0:0:00", intP, "load:13", intP, "load:2"),
		// A method with type parameters of its own is not the method
		// of an interface.
		uni("0:0:1:0", wantsM, "tname:1:Z basic:2 named dup var:1:r univ:any tparam:1:T sig:0:0:0:1:0:1 func:1:M addmethod"),
		// Two interfaces whose method returns a type parameter over
		// a slice of the interface.
		uniAfter(throughParam(40)+" "+throughParam(50), "0:0:0:2", "load:41", "load:51"),
		uniAfter(throughParam(40)+" "+throughParam(50), "0:0:1:0", "load:41", "load:51"),
		// An interface whose method returns a type parameter over a
		// struct, which embeds a type whose method returns the
		// interface, against two interfaces inside each other.
		uniAfter(throughStruct(40)+" "+throughMethod(50), "0:0:1:2", "load:41", "load:51"),
		uniAfter(throughStruct(40)+" "+throughMethod(50), "0:0:0:2", "load:41", "load:51"),
		// More types than type parameters.
		uni("1:2:1:1", "basic:2", "basic:17", intP, "basic:2"),
		// An interface inside itself, against itself and against
		// another one: with the same method, with another method,
		// and with a method that returns something else.
		uni("0:0:1:2", twice(inItself("M", 30), inItself("M", 32)), ""), uni("0:0:1:0", twice(inItself("M", 30), inItself("M", 32)), ""),
		uni("0:0:0:0", twice(inItself("M", 30), inItself("M", 32)), ""), uni("0:0:1:2", twice(inItself("M", 30), inItself("N", 32)), ""),
		uni("0:0:1:2", inItself("M", 30)+" load:31", "basic:2 param:1: sig:0:1:0:0:0:0 func:1:M iface:1:0"),
		uni("0:0:1:2", inItself("M", 30)+" load:31 dup", ""), uni("0:0:1:1", twice(inItself("M", 30), inItself("M", 32)), ""),
		uni("0:0:1:2", twice(inItself("M", 30), inItself("M", 32)), "alias:1:B swap alias:1:A"),
		uniAfter(inEachOther(intP, 40)+" "+inEachOther("basic:2", 50), "1:0:1:2", "load:41", "load:51"),
		uniAfter(inEachOther(intP, 40)+" "+inEachOther("basic:2", 50), "1:0:1:1", "load:41", "load:51"),
		uniAfter(inEachOther(intP, 40)+" "+inEachOther("basic:2", 50), "1:0:0:1", "load:41", "load:51"),
		uniAfter(inEachOther("basic:17", 40)+" "+inEachOther("basic:2", 50), "1:0:1:2", "load:41", "load:51"),
	}
}

// inItself makes an interface whose one method returns the interface,
// and keeps it under the number after kept.
func inItself(method string, kept int) string {
	return fmt.Sprintf("niltype param:1: keep:%d sig:0:1:0:0:0:0 func:1:%s iface:1:0 keep:%d load:%d load:%d settype",
		kept, method, kept+1, kept, kept+1)
}

// inEachOther makes two interfaces: the method M of the first returns
// the second, whose method M returns the first and whose method Get
// returns the type that elem makes. The first is kept under the number
// after kept.
func inEachOther(elem string, kept int) string {
	return fmt.Sprintf("niltype param:1: keep:%d sig:0:1:0:0:0:0 func:1:M iface:1:0 keep:%d %s param:1: sig:0:1:0:0:0:0 "+
		"func:1:Get load:%d param:1: sig:0:1:0:0:0:0 func:1:M iface:2:0 keep:%d load:%d load:%d settype",
		kept, kept+1, elem, kept+1, kept+2, kept, kept+2)
}

// throughParam makes an interface whose method M returns a type
// parameter over ~[]I, where I is the interface, and keeps the
// interface under the number after kept.
func throughParam(kept int) string {
	return fmt.Sprintf("niltype param:1: keep:%d sig:0:1:0:0:0:0 func:1:M iface:1:0 keep:%d "+
		"slice union:1:1 iface:0:1 tparam:1:Q load:%d swap settype", kept, kept+1, kept)
}

// throughStruct makes an interface whose method M returns a type
// parameter over ~struct{ E }, where the method N of E returns the
// interface, and keeps the interface under the number after kept.
func throughStruct(kept int) string {
	return fmt.Sprintf("tname:1:E basic:2 named keep:%d field:1:E:1 struct:1 union:1:1 iface:0:1 tparam:1:Q "+
		"param:1: sig:0:1:0:0:0:0 func:1:M iface:1:0 keep:%d load:%d dup var:1:r load:%d param:1: "+
		"sig:0:1:0:1:0:0 func:1:N addmethod", kept, kept+1, kept, kept+1)
}

// throughMethod makes an interface whose method M returns an interface
// whose method N returns the first, which is kept under the number
// after kept.
func throughMethod(kept int) string {
	return fmt.Sprintf("niltype param:1: keep:%d sig:0:1:0:0:0:0 func:1:N iface:1:0 param:1: sig:0:1:0:0:0:0 "+
		"func:1:M iface:1:0 keep:%d load:%d swap settype", kept, kept+1, kept)
}

// twice makes two interfaces inside themselves, which keep themselves
// as 31 and 33, and leaves the two on top.
func twice(first, second string) string {
	return first + " " + second + " load:31 load:33"
}

// A shape is a type that a random program of unification makes: a
// leaf written out, a bound type parameter, or a kind over other
// shapes.
type shape struct {
	words string
	// bound is the type parameter that the shape is, from 1, or 0.
	bound int
	kind  string
	kids  []*shape
}

// unifying makes the random programs of unification.
type unifying struct {
	random *rand.Rand
	// bound is how many type parameters the unifier binds.
	bound int
	// stands is what each stands for in the types that are held
	// against the patterns.
	stands []*shape
	names  int
}

var shapeLeaves = []string{"basic:2", "basic:2", "basic:17", "basic:17", "basic:1", "univ:byte", "basic:8", "load:1", "load:2",
	"load:3", "load:4", "load:16", "load:17", "load:18", "load:20", "load:21", "univ:any", "univ:error", "load:13", "load:14",
	"load:15", "basic:2 slice", "basic:2 chan:0", "basic:2 chan:2", "load:6 basic:2 inst:1:1", "load:8 basic:17 inst:1:1",
	"load:19 basic:2 inst:1:1", wantsM, "basic:2 " + getsInt, "load:6", "basic:0"}

func (g *unifying) leaf() *shape {
	return &shape{words: shapeLeaves[g.random.IntN(len(shapeLeaves))]}
}

// pattern makes a shape with type parameters in it.
func (g *unifying) pattern(depth int) *shape {
	if g.bound > 0 && g.random.IntN(3-min(depth, 1)) == 0 {
		// A type parameter, more often at the end.
		return &shape{bound: 1 + g.random.IntN(g.bound)}
	}
	if depth == 0 || g.random.IntN(4) == 0 {
		return g.leaf()
	}
	kid := func() *shape { return g.pattern(depth - 1) }
	switch kind := g.random.IntN(14); kind {
	case 0, 1:
		return &shape{kind: "slice", kids: []*shape{kid()}}
	case 2:
		return &shape{kind: "pointer", kids: []*shape{kid()}}
	case 3:
		return &shape{kind: fmt.Sprint("array:", g.random.IntN(3)-1), kids: []*shape{kid()}}
	case 4:
		return &shape{kind: fmt.Sprint("chan:", g.random.IntN(3)), kids: []*shape{kid()}}
	case 5:
		return &shape{kind: "map", kids: []*shape{kid(), kid()}}
	case 6, 7:
		kids := []*shape{kid()}
		if g.random.IntN(2) == 0 {
			kids = append(kids, kid())
		}
		return &shape{kind: "struct", kids: kids}
	case 8, 9:
		kids := []*shape{kid()}
		for g.random.IntN(2) == 0 && len(kids) < 3 {
			kids = append(kids, kid())
		}
		return &shape{kind: fmt.Sprint("func:", g.random.IntN(len(kids)+1)), kids: kids}
	case 10:
		kids := []*shape{kid()}
		if g.random.IntN(3) == 0 {
			kids = append(kids, kid())
		}
		return &shape{kind: "iface", kids: kids}
	case 11:
		return &shape{kind: "inst:6", kids: []*shape{kid()}}
	case 12:
		return &shape{kind: []string{"inst:8", "inst:19"}[g.random.IntN(2)], kids: []*shape{kid()}}
	}
	return &shape{kind: "alias", kids: []*shape{kid()}}
}

// write returns the words of a shape: as it is, or as the other type
// that it is held against, with what the type parameters stand for and
// a change here and there.
func (g *unifying) write(s *shape, other bool) []string {
	if other && g.random.IntN(14) == 0 {
		return g.changed(s)
	}
	return g.plain(s, other)
}

// plain returns the words of a shape that is not changed itself.
func (g *unifying) plain(s *shape, other bool) []string {
	switch {
	case s.bound > 0 && other:
		return g.write(g.stands[s.bound-1], false)
	case s.bound > 0:
		return []string{fmt.Sprint("load:", 9+s.bound)}
	case s.kind == "":
		return strings.Fields(s.words)
	}
	var words []string
	kind, count, _ := strings.Cut(s.kind, ":")
	switch kind {
	case "struct":
		for i, kid := range s.kids {
			words = append(words, g.write(kid, other)...)
			words = append(words, fmt.Sprintf("field:1:%c:0", 'x'+i))
		}
		return append(words, fmt.Sprint("struct:", len(s.kids)))
	case "func":
		results := number(count)
		for _, kid := range s.kids {
			words = append(words, g.write(kid, other)...)
			words = append(words, "param:1:")
		}
		return append(words, fmt.Sprintf("sig:%d:%d:0:0:0:0", len(s.kids)-results, results))
	case "iface":
		for i, kid := range s.kids {
			words = append(words, g.write(kid, other)...)
			words = append(words, "param:1:", "sig:0:1:0:0:0:0", []string{"func:1:Get", "func:1:M"}[i])
		}
		return append(words, fmt.Sprintf("iface:%d:0", len(s.kids)))
	case "inst":
		words = append(words, "load:"+count)
		words = append(words, g.write(s.kids[0], other)...)
		return append(words, fmt.Sprint("inst:1:", g.random.IntN(2)))
	case "alias":
		g.names++
		return append(g.write(s.kids[0], other), fmt.Sprint("alias:1:A", g.names))
	}
	for _, kid := range s.kids {
		words = append(words, g.write(kid, other)...)
	}
	return append(words, s.kind)
}

// changed writes a shape as another type: another one altogether, the
// shape under a name, behind an alias, or with another direction or
// length.
func (g *unifying) changed(s *shape) []string {
	g.names++
	kind, _, _ := strings.Cut(s.kind, ":")
	switch choice := g.random.IntN(6); {
	case choice == 0:
		return g.write(g.pattern(1), false)
	case choice == 1:
		return g.write(g.leaf(), false)
	case choice == 2 && s.kind != "" && kind != "inst" && kind != "alias":
		// A defined type cannot be over a defined type.
		words := []string{fmt.Sprint("tname:1:N", g.names)}
		return append(append(words, g.plain(s, true)...), "named")
	case choice == 3:
		return append(g.plain(s, true), fmt.Sprint("alias:1:B", g.names))
	case kind == "chan":
		return append(g.write(s.kids[0], true), fmt.Sprint("chan:", g.random.IntN(3)))
	case kind == "array":
		return append(g.write(s.kids[0], true), fmt.Sprint("array:", g.random.IntN(3)-1))
	}
	return g.plain(s, false)
}

// program makes a program of unification: up to three type
// parameters, some with a type argument, and up to four pairs.
func (g *unifying) program() []string {
	g.bound = g.random.IntN(4)
	g.stands = nil
	for range g.bound {
		stands := g.pattern(1)
		if g.random.IntN(3) > 0 {
			// Mostly a type without type parameters.
			stands = g.leaf()
		}
		g.stands = append(g.stands, stands)
	}
	var program []string
	for bound := range g.bound {
		program = append(program, fmt.Sprint("load:", 10+bound))
	}
	given := 0
	if g.bound > 0 && g.random.IntN(4) == 0 {
		given = 1 + g.random.IntN(g.bound)
	}
	for at := range given {
		switch g.random.IntN(6) {
		case 0:
			program = append(program, "niltype")
		case 1:
			program = append(program, g.write(g.leaf(), false)...)
		default:
			program = append(program, g.write(g.stands[at], false)...)
		}
	}
	modes := ""
	for pair := 0; pair < 4 && (pair == 0 || g.random.IntN(2) == 0); pair++ {
		pattern := g.pattern(2)
		x, y := g.write(pattern, false), g.write(pattern, true)
		if g.random.IntN(3) == 0 {
			x, y = y, x
		}
		program = append(append(program, x...), y...)
		modes += string("1111002223"[g.random.IntN(10)])
	}
	inter := 1
	if g.random.IntN(4) == 0 {
		inter = 0
	}
	return withPieces(append(program, fmt.Sprintf("nify:%d:%d:%d:%s", g.bound, given, inter, modes)))
}

// unified records a pair of types as a unifier without type
// parameters holds them against each other: loosely, with and without
// inferring from interfaces, and as the same.
func (r *recorder) unified(pair []string) {
	for _, last := range []string{"nify:0:0:1:0", "nify:0:0:0:0", "nify:0:0:1:2"} {
		r.record("unify", append(append([]string{}, pair...), last), observeUnify)
	}
}

// fixedUnify records the programs of unification that every recording
// has.
func (r *recorder) fixedUnify() {
	for _, program := range writtenUnify() {
		r.record("unify", program, observeUnify)
	}
	for _, program := range fixedPairs() {
		r.unified(program)
	}
	for _, list := range [][]string{writtenImplements, writtenMissing, writtenWanting} {
		for _, program := range list {
			r.unified(strings.Fields(program))
		}
	}
}
