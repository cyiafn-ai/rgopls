package main

import (
	"fmt"
	"go/types"
	"strings"
)

// observeMethods runs a program and returns the methods of the defined
// type it leaves, as Named.NumMethods and Named.Method give them: each
// as an object with its receiver and the method it was made from, and
// its parameters and results the same way, so that the copies show
// that an instance makes.
func observeMethods(_ string, program []string) (answer string) {
	defer func() {
		if recover() != nil {
			answer = "panic"
		}
	}()
	top, m := run(program)
	t, ok := top.(types.Type)
	if !ok {
		return skipped
	}
	named, ok := types.Unalias(t).(*types.Named)
	if !ok {
		return skipped
	}
	relative := types.RelativeTo(m.pkgs[1])
	var out strings.Builder
	fmt.Fprintf(&out, "n=%d", named.NumMethods())
	// The last method first: an instance makes each when it is asked
	// for, in whatever order.
	for i := named.NumMethods() - 1; i >= 0; i-- {
		method := named.Method(i)
		object(&out, method, relative)
		signature := method.Signature()
		if recv := signature.Recv(); recv != nil {
			object(&out, recv, relative)
		}
		fmt.Fprintf(&out, " rparams=%d tparams=%d", signature.RecvTypeParams().Len(), signature.TypeParams().Len())
		vars(&out, signature.Params(), relative)
		vars(&out, signature.Results(), relative)
		// Asked again, a method is the one it was.
		fmt.Fprintf(&out, " again=%t", named.Method(i) == method)
	}
	return out.String()
}

// methodNames are the names of the methods of generic types, with the
// place of the method after them.
var methodNames = []string{"M", "m", "Get", "A"}

// methods adds up to three methods to the generic type kept as at,
// which has count type parameters and is on top. Each has type
// parameters of its own for the receiver, as the checker makes them,
// and the instance of the type with them, or a pointer to it, for a
// receiver.
func (g *gen) methods(at, count, depth int, pkg string) []string {
	var program []string
	for i := range 1 + g.random.IntN(3) {
		scope := len(g.params)
		var numbers []int
		for range count {
			number, keep := g.keep()
			program = append(program, "univ:any", "tparam:1:"+g.pick([]string{"R", "S", "P"}), keep)
			numbers = append(numbers, number)
		}
		g.params = append(g.params, numbers...)
		program = append(program, load(at))
		program = append(program, loads(numbers)...)
		program = append(program, fmt.Sprintf("inst:%d:%d", count, g.ctxt()))
		if g.random.IntN(2) == 0 {
			program = append(program, "pointer")
		}
		program = append(program, "var:1:r", fmt.Sprint("roll:", count))
		params, results := g.random.IntN(3), g.random.IntN(3)
		for range params + results {
			program = append(program, g.typ(depth)...)
			program = append(program, "param:1:"+g.pick([]string{"", "x", "y"}))
		}
		g.params = g.params[:scope]
		name := fmt.Sprint(g.pick(methodNames), i)
		g.names = append(g.names, name)
		program = append(program, fmt.Sprintf("sig:%d:%d:0:1:%d:0", params, results, count),
			fmt.Sprintf("func:%s:%s", pkg, name), "addmethod")
	}
	return program
}

// methodful makes one or two generic types with methods and an
// instance of one, or a pointer to it.
func (g *gen) methodfulInstance() []string {
	depth := g.random.IntN(2)
	var program []string
	for range 1 + g.random.IntN(2) {
		program = append(program, g.define(depth)...)
	}
	program = append(program, g.instance(depth)...)
	if g.random.IntN(4) == 0 {
		program = append(program, "pointer")
	}
	return program
}

// otherwise returns the instance that a program ends in by another
// context, or another instance.
func (g *gen) otherwise(instance []string, depth int) []string {
	last := len(instance) - 1
	if g.random.IntN(3) == 0 || !strings.HasPrefix(instance[last], "inst:") {
		return g.instance(depth)
	}
	parts := strings.Split(instance[last], ":")
	other := append([]string{}, instance[:last]...)
	return append(other, fmt.Sprintf("inst:%s:%d", parts[1], g.random.IntN(4)))
}

// embedding makes a struct that embeds instances of a generic type
// with methods: one beside a defined struct that embeds an identical
// one or another, or two such structs side by side.
func (g *gen) embedding() []string {
	depth := g.random.IntN(2)
	program := g.define(depth)
	first := g.instance(depth)
	second := g.otherwise(first, depth)
	pointer := func(instance []string) []string {
		if g.random.IntN(3) == 0 {
			return append(instance, "pointer")
		}
		return instance
	}
	inner := func(name string, instance []string) []string {
		words := append([]string{"tname:1:" + name}, pointer(instance)...)
		return append(words, "field:1:E:1", "struct:1", "named", "field:1:"+name+":1")
	}
	program = append(program, inner("S", first)...)
	if g.random.IntN(2) == 0 {
		program = append(program, pointer(second)...)
		program = append(program, "field:1:E:1")
	} else {
		program = append(program, inner("T", second)...)
	}
	return append(program, "struct:2")
}

// wanting makes an interface with one or two methods that have the
// names of methods that were added, or other names.
func (g *gen) wanting(depth int) []string {
	count := 1 + g.random.IntN(2)
	var program []string
	seen := map[string]bool{}
	made := 0
	for range count {
		name := "Other"
		if len(g.names) > 0 && g.random.IntN(6) > 0 {
			name = g.names[g.random.IntN(len(g.names))]
		}
		if seen[name] {
			continue
		}
		seen[name] = true
		made++
		params, results := g.random.IntN(2), g.random.IntN(2)
		for range params + results {
			program = append(program, g.leaf()...)
			program = append(program, "param:1:")
		}
		_ = depth
		program = append(program, fmt.Sprintf("sig:%d:%d:0:0:0:0", params, results), "func:1:"+name)
	}
	return append(program, fmt.Sprintf("iface:%d:0", made))
}

// methodful3 records a random program of each shape. Every eighth
// program is made by the generator of the generics part, to see a type
// without methods too.
func (r *recorder) methodful3(i int) {
	g := newGen(r.methods)
	g.methodful = i%8 != 7
	r.within = "methods"
	defer func() { r.within = "" }()
	instance := g.methodfulInstance()
	r.record("meth", instance, observeMethods)
	r.record("look", instance, observeLook)
	r.record("mset", instance, observeMset)
	wanting := append(instance, g.wanting(1)...)
	r.record("missing", wanting, observeMissing)
	r.implementing(wanting)
	g = newGen(r.methods)
	g.methodful = true
	embedding := g.embedding()
	r.record("look", embedding, observeLook)
	r.record("mset", embedding, observeMset)
	wanting = append(embedding, g.wanting(1)...)
	r.record("missing", wanting, observeMissing)
	r.implementing(wanting)
}

const (
	// getter gives G[P any], which is on top, the method Get() R of the
	// receiver r G[R], with R kept as 6.
	getter = "univ:any tparam:1:R keep:6 load:1 load:6 inst:1:0 var:1:r swap load:6 param:1: " +
		"sig:0:1:0:1:1:0 func:1:Get addmethod "
	// setter gives it the method Set(x R) of the receiver r *G[R], with
	// R kept as 7.
	setter = "univ:any tparam:1:R keep:7 load:1 load:7 inst:1:0 pointer var:1:r swap load:7 param:1:x " +
		"sig:1:0:0:1:1:0 func:1:Set addmethod "
	// lenner gives it the method Len() int of the receiver r G[R], with
	// R kept as 9.
	lenner = "univ:any tparam:1:R keep:9 load:1 load:9 inst:1:0 var:1:r swap basic:2 param:1: " +
		"sig:0:1:0:1:1:0 func:1:Len addmethod "
)

// writtenMethods are programs written by hand that leave a defined type
// to ask for its methods and to look names up in.
var writtenMethods = []string{
	// The generic type itself, an instance, and a pointer to one.
	sliced + getter + setter, sliced + getter + setter + "basic:2 inst:1:0",
	sliced + getter + setter + "basic:2 inst:1:0 pointer", sliced + getter + setter + "basic:2 inst:1:1 under",
	// No methods, and a type that is no instance.
	sliced + "basic:2 inst:1:0", "tname:1:T basic:2 named sig:0:0:0:0:0:0 func:1:M addmethod",
	// The wrong number of type arguments.
	sliced + getter + "basic:2 basic:17 inst:2:0",
	// A type argument that is a type parameter, and one that is an
	// instance.
	sliced + getter + "univ:any tparam:1:Q inst:1:0", sliced + getter + "load:1 load:1 basic:2 inst:1:0 inst:1:0",
	// A method without a receiver, and one whose receiver has no type
	// parameters.
	sliced + "load:2 param:1:x sig:1:0:0:0:0:0 func:1:M addmethod basic:2 inst:1:0",
	sliced + "load:1 basic:17 inst:1:0 var:1:r load:2 param:1:x sig:1:0:0:1:0:0 func:1:M addmethod basic:2 inst:1:0",
	// A method without a type.
	sliced + "niltype func:1:M addmethod basic:2 inst:1:0",
	// A method whose type names the type itself.
	sliced + "univ:any tparam:1:R keep:6 load:1 load:6 inst:1:0 var:1:r swap load:1 load:6 inst:1:0 pointer param:1:x " +
		"load:1 basic:17 inst:1:0 param:1: sig:1:1:0:1:1:0 func:1:Next addmethod basic:2 inst:1:0",
	// An instance of an instance.
	sliced + getter + "basic:2 inst:1:0 basic:17 inst:1:0",
	// Two instances by one context are one type with one method.
	sliced + getter + "dup basic:2 inst:1:1 swap basic:2 inst:1:1",
	// An instance of an instance that was asked for a method before:
	// it has the methods that the inner one has a place for, and Go
	// panics where it reads a place that is not made.
	sliced + getter + "basic:2 inst:1:0 method:0 basic:17 inst:1:0",
	sliced + getter + setter + "basic:2 inst:1:0 method:1 basic:17 inst:1:0",
	// A method that is not there, the methods made last to first, and a
	// method of the generic type itself.
	sliced + getter + "basic:2 inst:1:0 method:1", sliced + getter + setter + "basic:2 inst:1:0 method:1",
	sliced + getter + "method:0",
	// The generic type gets a method after an instance, kept as 8, has
	// made all of its own: the instance keeps those and Go panics for
	// the new one. After it has made some, Go panics for each.
	sliced + getter + "basic:2 inst:1:0 method:0 keep:8 load:1 " + setter + "load:8",
	sliced + getter + setter + "basic:2 inst:1:0 method:1 method:0 keep:8 load:1 " + lenner + "load:8",
	sliced + getter + setter + "basic:2 inst:1:0 method:0 keep:8 load:1 " + lenner + "load:8",
	// An interface that embeds an alias of its type parameter: Go
	// panics for its type set, in the generic type and in an instance,
	// each time it is asked of types made anew.
	broken, broken + "basic:2 inst:1:0", broken + "basic:2 inst:1:0 " + embedded + "struct:1",
}

// broken leaves a generic interface type H kept as 1, which embeds an
// alias of its type parameter.
const broken = "tname:1:H niltype named keep:1 univ:any tparam:1:Q keep:2 load:1 load:2 settparams:1 " +
	"load:2 alias:1:B iface:0:1 setunder "

// embedded embeds what is on top, under the name E.
const embedded = "field:1:E:1 "

// writtenEmbedded are programs written by hand that leave a struct
// which embeds instances, to look names up in.
var writtenEmbedded = []string{
	// An instance and a pointer to one.
	sliced + getter + setter + "basic:2 inst:1:0 " + embedded + "struct:1",
	sliced + getter + setter + "basic:2 inst:1:0 pointer " + embedded + "struct:1",
	// An instance beside a struct that embeds an identical one, which
	// another context made.
	sliced + getter + setter + "keep:8 tname:1:S load:8 basic:2 inst:1:1 " + embedded + "struct:1 named field:1:S:1 " +
		"load:8 basic:2 inst:1:2 " + embedded + "struct:2",
	// Two structs side by side that embed identical instances, and two
	// that embed others.
	sliced + getter + setter + "keep:8 tname:1:S load:8 basic:2 inst:1:1 " + embedded + "struct:1 named field:1:S:1 " +
		"tname:1:T load:8 basic:2 inst:1:2 " + embedded + "struct:1 named field:1:T:1 struct:2",
	sliced + getter + setter + "keep:8 tname:1:S load:8 basic:2 inst:1:1 " + embedded + "struct:1 named field:1:S:1 " +
		"tname:1:T load:8 basic:17 inst:1:2 " + embedded + "struct:1 named field:1:T:1 struct:2",
	// Identical instances embedded side by side are one type twice.
	sliced + getter + "keep:8 load:8 basic:2 inst:1:1 field:1:E:1 load:8 basic:2 inst:1:2 field:1:F:1 struct:2",
	// Two generic types of two packages that embed each other: the
	// instances on the way are new types every time and identical.
	g1 + h2 + "load:1 load:4 inst:1:0 pointer field:1:G:1 struct:1 setunder " +
		"load:1 load:3 load:2 inst:1:0 pointer field:1:H:1 struct:1 setunder basic:2 inst:1:0",
	g1 + h1 + "load:1 load:4 inst:1:0 pointer field:1:G:1 struct:1 setunder " +
		"load:1 load:3 load:2 inst:1:0 pointer field:1:H:1 struct:1 setunder basic:2 inst:1:0",
}

// wants is an interface with Get() int, and wantsText one with Get()
// string.
const (
	wants     = "basic:2 param:1: sig:0:1:0:0:0:0 func:1:Get iface:1:0"
	wantsText = "basic:17 param:1: sig:0:1:0:0:0:0 func:1:Get iface:1:0"
	wantsSet  = "basic:2 param:1:x sig:1:0:0:0:0:0 func:1:Set iface:1:0"
)

// writtenWanting are programs written by hand that leave a type under
// an interface.
var writtenWanting = []string{
	sliced + getter + setter + "basic:2 inst:1:0 " + wants, sliced + getter + setter + "basic:2 inst:1:0 " + wantsText,
	sliced + getter + setter + "basic:17 inst:1:0 " + wantsText, sliced + getter + setter + "basic:2 inst:1:0 " + wantsSet,
	sliced + getter + setter + "basic:2 inst:1:0 pointer " + wantsSet,
	sliced + getter + setter + "basic:2 inst:1:0 " + embedded + "struct:1 " + wants,
	sliced + getter + setter + "basic:2 inst:1:0 " + embedded + "struct:1 " + wantsSet,
	// An interface that is an instance, with a method of the type
	// parameter.
	sliced + getter + "keep:8 tname:1:I niltype named keep:9 univ:any tparam:1:Q keep:10 load:9 load:10 settparams:1 " +
		"load:10 param:1: sig:0:1:0:0:0:0 func:1:Get iface:1:0 setunder load:8 basic:2 inst:1:0 load:9 basic:2 inst:1:0",
	sliced + getter + "keep:8 tname:1:I niltype named keep:9 univ:any tparam:1:Q keep:10 load:9 load:10 settparams:1 " +
		"load:10 param:1: sig:0:1:0:0:0:0 func:1:Get iface:1:0 setunder load:8 basic:2 inst:1:0 load:9 basic:17 inst:1:0",
	// A method with type parameters of its own, found under another
	// name.
	"tname:1:T basic:2 named univ:any tparam:1:P sig:0:0:0:0:0:1 func:1:M0 addmethod sig:0:0:0:0:0:0 func:1:m0 iface:1:0",
	// A type whose type set Go panics for, and an interface like that.
	broken + "basic:2 inst:1:0 " + wants, sliced + getter + "basic:2 inst:1:0 " + broken + "basic:2 inst:1:0",
}

// fixedMethods records the programs of methods that every recording
// has.
func (r *recorder) fixedMethods() {
	r.within = "methods"
	defer func() { r.within = "" }()
	for _, program := range writtenMethods {
		words := strings.Fields(program)
		r.record("meth", words, observeMethods)
		r.record("look", words, observeLook)
		r.record("mset", words, observeMset)
	}
	for _, program := range writtenEmbedded {
		words := strings.Fields(program)
		r.record("look", words, observeLook)
		r.record("mset", words, observeMset)
	}
	for _, program := range writtenWanting {
		r.record("missing", strings.Fields(program), observeMissing)
	}
}
