package main

import (
	"fmt"
	"go/types"
	"math/rand/v2"
	"os"
	"runtime/debug"
	"slices"
	"strings"
)

// observeInst runs a program and returns what its result is made of: an
// instance with what it was made from and its underlying type, with
// every field, method and parameter as an object, so that a copy that
// the substitution made shows.
func observeInst(_ string, program []string) (answer string) {
	defer func() {
		if cause := recover(); cause != nil {
			answer = "panic"
			if comparedGeneric(string(debug.Stack())) {
				answer = skipped
			}
			explain(cause)
		}
	}()
	top, m := run(program)
	t, ok := top.(types.Type)
	if !ok {
		return skipped
	}
	relative := types.RelativeTo(m.pkgs[1])
	var out strings.Builder
	out.WriteString(types.TypeString(t, relative))
	switch t := t.(type) {
	case *types.Named:
		fmt.Fprintf(&out, " of=%s args=%d params=%d", types.TypeString(t.Origin(), relative),
			t.TypeArgs().Len(), t.TypeParams().Len())
		deep(&out, t.Underlying(), relative)
		fmt.Fprintf(&out, " back=%d", back(t))
	case *types.Alias:
		fmt.Fprintf(&out, " of=%s args=%d params=%d rhs=%s", types.TypeString(t.Origin(), relative),
			t.TypeArgs().Len(), t.TypeParams().Len(), types.TypeString(t.Rhs(), relative))
		deep(&out, types.Unalias(t), relative)
	default:
		deep(&out, t, relative)
	}
	// A context gives the instance it has for the same type arguments.
	if len(m.stack) > 0 {
		if below, ok := m.stack[len(m.stack)-1].(types.Type); ok {
			fmt.Fprintf(&out, " one=%t", below == t)
		}
	}
	return out.String()
}

// back is how many defined types are on the way from t back to t
// itself, through first fields and the elements of pointers and
// slices, and -1 where the way does not come back: a type that is
// inside itself is one type when a context found it again.
func back(t *types.Named) int {
	var at types.Type = t
	for hops := 0; hops < 6; {
		switch u := at.(type) {
		case *types.Named:
			if hops > 0 && u == t {
				return hops
			}
			hops++
			at = u.Underlying()
		case *types.Pointer:
			at = u.Elem()
		case *types.Slice:
			at = u.Elem()
		case *types.Struct:
			if u.NumFields() == 0 {
				return -1
			}
			at = u.Field(0).Type()
		default:
			return -1
		}
	}
	return -1
}

// deep writes a type and the objects it is made of.
func deep(out *strings.Builder, t types.Type, relative types.Qualifier) {
	out.WriteString(" is=" + types.TypeString(t, relative))
	switch t := t.(type) {
	case *types.Struct:
		for i := range t.NumFields() {
			object(out, t.Field(i), relative)
		}
	case *types.Interface:
		for i := range t.NumExplicitMethods() {
			object(out, t.ExplicitMethod(i), relative)
		}
		out.WriteString(" set=" + setText(t))
	case *types.Signature:
		if recv := t.Recv(); recv != nil {
			object(out, recv, relative)
		}
		vars(out, t.Params(), relative)
		vars(out, t.Results(), relative)
	case *types.Tuple:
		vars(out, t, relative)
	}
}

func vars(out *strings.Builder, tuple *types.Tuple, relative types.Qualifier) {
	for i := range tuple.Len() {
		object(out, tuple.At(i), relative)
	}
}

// object writes an object, and the one it was copied from if it is a
// copy.
func object(out *strings.Builder, obj types.Object, relative types.Qualifier) {
	out.WriteString(" {" + types.ObjectString(obj, relative))
	var origin types.Object = obj
	switch obj := obj.(type) {
	case *types.Var:
		origin = obj.Origin()
	case *types.Func:
		origin = obj.Origin()
		// A method of an interface has the interface for a receiver,
		// which Go does not write.
		if recv := obj.Signature().Recv(); recv != nil {
			out.WriteString(" recv=" + types.TypeString(recv.Type(), relative))
		}
	}
	if origin != obj {
		out.WriteString(" from " + types.ObjectString(origin, relative))
	}
	out.WriteString("}")
}

// A gen makes one program of generic types and instances of them. What
// is made once and used again is kept by number.
type gen struct {
	random *rand.Rand
	// kept is how many numbers are taken.
	kept int
	// params are the numbers of the type parameters that a type may
	// name where it is being made.
	params []int
	// made are the generic types that are finished, and self is the one
	// that is being made, which may only be named behind a pointer.
	made []generic
	self *generic
	// methodful says that a generic defined type gets methods, and
	// names are the names of the methods that were added.
	methodful bool
	names     []string
}

type generic struct {
	at, params int
}

func newGen(random *rand.Rand) *gen { return &gen{random: random} }

func (g *gen) keep() (int, string) {
	g.kept++
	return g.kept, fmt.Sprint("keep:", g.kept)
}

func load(at int) string { return fmt.Sprint("load:", at) }

func (g *gen) pick(list []string) string { return list[g.random.IntN(len(list))] }

var genNames = []string{"x", "y", "f", "Value", "X", "next"}

// leaf makes a type of no other type: a type parameter half the time
// where there is one.
func (g *gen) leaf() []string {
	if len(g.params) > 0 && g.random.IntN(2) == 0 {
		return []string{load(g.params[g.random.IntN(len(g.params))])}
	}
	return strings.Fields(g.pick([]string{"basic:2", "basic:17", "basic:8", "basic:1", "basic:14", "univ:byte",
		"univ:any", "univ:error", "univ:rune", "basic:2 alias:1:A", "tname:1:N basic:2 named",
		"tname:2:N basic:17 slice named", "struct:0"}))
}

// signature makes a function type whose parameters may have names,
// which do not count when two are compared. With generic it may have
// type parameters of its own.
func (g *gen) signature(depth int, recv []string, generic bool) []string {
	var program []string
	receiver, tparams := 0, 0
	if recv != nil {
		program = append(append(program, recv...), "var:1:r")
		receiver = 1
	}
	scope := len(g.params)
	if generic && g.random.IntN(4) == 0 {
		tparams = 1 + g.random.IntN(2)
		for range tparams {
			program = append(program, g.typeParam(depth)...)
		}
	}
	params, results := g.random.IntN(3), g.random.IntN(3)
	variadic := 0
	for i := range params + results {
		program = append(program, g.typ(depth)...)
		if i == params-1 && g.random.IntN(4) == 0 {
			// The last parameter is a slice, or an instance that may
			// be one.
			variadic = 1
			if g.random.IntN(3) > 0 {
				program = append(program, "slice")
			}
		}
		program = append(program, "param:1:"+g.pick([]string{"", "x", "y"}))
	}
	g.params = g.params[:scope]
	return append(program, fmt.Sprintf("sig:%d:%d:%d:%d:0:%d", params, results, variadic, receiver, tparams))
}

// typeParam makes a type parameter that the types after it may name.
// It stays on the stack.
func (g *gen) typeParam(depth int) []string {
	var program []string
	switch g.random.IntN(6) {
	case 0:
		program = []string{"univ:comparable"}
	case 1:
		// A constraint over what is in scope, as [S ~[]E, E any].
		program = append(g.typ(depth), "slice", "union:1:1", "iface:0:1", "implicit")
	case 2:
		program = append(g.signature(depth, nil, false), "func:1:M", "iface:1:0")
	case 3:
		// An instance, which Go expands to see whether it is an
		// interface.
		program = g.instance(depth)
	default:
		program = []string{"univ:any"}
	}
	at, keep := g.keep()
	g.params = append(g.params, at)
	return append(program, "tparam:1:"+g.pick([]string{"P", "Q", "T", "E", "int"}), keep)
}

// instance makes an instance of a generic type that is finished, or of
// the one that is being made behind a pointer, a slice or a channel:
// Go does not return from a type that is inside itself otherwise.
func (g *gen) instance(depth int) []string {
	var of generic
	wrap := ""
	switch {
	case g.self != nil && (len(g.made) == 0 || g.random.IntN(2) == 0):
		of = *g.self
		wrap = g.pick([]string{"pointer", "slice", "chan:0"})
	case len(g.made) > 0:
		of = g.made[g.random.IntN(len(g.made))]
	default:
		return g.leaf()
	}
	program := []string{load(of.at)}
	count := of.params
	if g.random.IntN(12) == 0 {
		count += g.random.IntN(3) - 1
	}
	if count <= 0 {
		return g.leaf()
	}
	for range count {
		program = append(program, g.typ(depth)...)
	}
	program = append(program, fmt.Sprintf("inst:%d:%d", count, g.ctxt()))
	if wrap != "" {
		program = append(program, wrap)
	}
	return program
}

// ctxt picks a context: the first one half the time, so that instances
// meet again.
func (g *gen) ctxt() int {
	if g.random.IntN(2) == 0 {
		return 1
	}
	return g.random.IntN(4)
}

// typ makes a type.
func (g *gen) typ(depth int) []string {
	if depth <= 0 {
		return g.leaf()
	}
	depth--
	one := func(word string) []string { return append(g.typ(depth), word) }
	switch g.random.IntN(16) {
	case 0:
		return one("slice")
	case 1:
		return one("pointer")
	case 2:
		return append(g.typ(depth), one("map")...)
	case 3:
		return one(fmt.Sprint("chan:", g.random.IntN(3)))
	case 4:
		return one(fmt.Sprint("array:", g.random.IntN(3)))
	case 5, 6:
		count := 1 + g.random.IntN(3)
		var program []string
		for i := range count {
			program = append(program, g.typ(depth)...)
			program = append(program, fmt.Sprintf("field:1:%s%d:%d", g.pick(genNames), i, g.random.IntN(5)/4))
		}
		word := fmt.Sprint("struct:", count)
		if g.random.IntN(4) == 0 {
			word += ":" + escape(g.pick(tags))
		}
		return append(program, word)
	case 7:
		return g.signature(depth, nil, true)
	case 8:
		return g.iface(depth)
	case 9, 10, 11:
		return g.instance(depth)
	case 12:
		return one("alias:1:" + g.pick([]string{"A", "B"}))
	case 13:
		// A defined type is over no defined type.
		return append(append([]string{"tname:1:" + g.pick([]string{"N", "M"})}, g.typ(depth)...), "slice", "named")
	}
	return g.leaf()
}

// iface makes an interface. A method may have the generic type that is
// being made for a receiver, as the checker gives it, and an embedded
// type is never an instance of that one.
func (g *gen) iface(depth int) []string {
	methods, embeddeds := g.random.IntN(3), g.random.IntN(3)
	var program []string
	for i := range methods {
		var recv []string
		if g.self != nil && g.random.IntN(2) == 0 {
			recv = []string{load(g.self.at)}
		} else if g.random.IntN(4) == 0 {
			recv = g.leaf()
		}
		program = append(program, g.signature(depth, recv, true)...)
		program = append(program, fmt.Sprintf("func:1:%s%d", g.pick([]string{"m", "M"}), i))
	}
	self := g.self
	g.self = nil
	for range embeddeds {
		if g.random.IntN(3) == 0 {
			program = append(program, g.typ(depth)...)
			program = append(program, g.typ(depth)...)
			program = append(program, fmt.Sprintf("union:2:%d%d", g.random.IntN(2), g.random.IntN(2)))
		} else {
			program = append(program, g.typ(depth)...)
		}
	}
	g.self = self
	return append(program, fmt.Sprintf("iface:%d:%d", methods, embeddeds))
}

// tparams makes count type parameters and returns their numbers.
func (g *gen) tparams(count, depth int) (program []string, at []int) {
	for range count {
		program = append(program, g.typeParam(depth)...)
	}
	return program, slices.Clone(g.params[len(g.params)-count:])
}

func loads(at []int) (program []string) {
	for _, at := range at {
		program = append(program, load(at))
	}
	return program
}

// define makes a generic defined type, alias or function type and keeps
// it.
func (g *gen) define(depth int) []string {
	count := 1 + g.random.IntN(3)
	scope := len(g.params)
	var program []string
	at, keep := g.keep()
	switch g.random.IntN(6) {
	case 0:
		// An alias: the type parameters, then what it stands for.
		params, numbers := g.tparams(count, depth)
		program = append(params, g.typ(depth)...)
		program = append(program, "alias:1:"+g.pick([]string{"A", "G"}))
		program = append(program, loads(numbers)...)
		program = append(program, fmt.Sprint("settparams:", count), keep)
	case 1:
		// A function type.
		params, numbers := g.tparams(count, depth)
		program = append(params, loads(numbers)...)
		sig := g.signature(depth, nil, false)
		last := strings.TrimSuffix(sig[len(sig)-1], ":0") + fmt.Sprint(":", count)
		program = append(append(program, sig[:len(sig)-1]...), last, keep)
	default:
		// A defined type, which its underlying type may name.
		name := fmt.Sprintf("tname:%d:%s", 1+g.random.IntN(2), g.pick([]string{"G", "H", "List"}))
		program = append(program, name, "niltype", "named", keep)
		params, numbers := g.tparams(count, depth)
		program = append(program, params...)
		program = append(program, load(at))
		program = append(program, loads(numbers)...)
		program = append(program, fmt.Sprint("settparams:", count))
		g.self = &generic{at, count}
		switch g.random.IntN(8) {
		case 0:
			program = append(program, load(numbers[0]))
		case 1:
			program = append(program, g.iface(depth)...)
		default:
			program = append(program, g.typ(depth)...)
			// A defined type is over no defined type.
			last := program[len(program)-1]
			if last == "named" || strings.HasPrefix(last, "inst:") || strings.HasPrefix(last, "alias:") ||
				strings.HasPrefix(last, "load:") {
				program = append(program, "pointer")
			}
		}
		g.self = nil
		program = append(program, "setunder")
		if g.methodful && g.random.IntN(5) > 0 {
			program = append(program, g.methods(at, count, depth, name[len("tname:"):len("tname:")+1])...)
		}
	}
	g.params = g.params[:scope]
	g.made = append(g.made, generic{at, count})
	return program
}

// program makes one or two generic types and an instance of one.
func (g *gen) program() []string {
	depth := g.random.IntN(3)
	var program []string
	for range 1 + g.random.IntN(2) {
		program = append(program, g.define(depth)...)
	}
	if g.random.IntN(3) == 0 {
		// A type parameter that an instance may have for an argument.
		program = append(program, g.typeParam(0)...)
	}
	program = append(program, g.instance(depth)...)
	switch g.random.IntN(8) {
	case 0:
		program = append(program, "pointer")
	case 1:
		program = append(program, "field:1:f:0", "struct:1")
	case 2:
		program = append(program, "under")
	}
	return program
}

// rename gives the parameters of a program other names and writes its
// basic types another way, so that what it makes is identical and has
// another text.
func (g *gen) rename(program []string) []string {
	program = slices.Clone(program)
	for i, word := range program {
		if g.random.IntN(2) == 0 {
			continue
		}
		switch word {
		case "param:1:x":
			program[i] = "param:1:y"
		case "param:1:":
			program[i] = "param:1:x"
		case "basic:8":
			program[i] = "univ:byte"
		case "univ:rune":
			program[i] = "basic:5"
		}
	}
	return program
}

// pair makes two instances to compare: of one generic type with the
// same arguments, the same written another way, or others.
func (g *gen) pair() []string {
	depth := 1 + g.random.IntN(2)
	program := g.define(depth)
	if g.random.IntN(2) == 0 {
		program = append(program, g.define(depth)...)
	}
	first := g.instance(depth)
	var second []string
	switch g.random.IntN(4) {
	case 0:
		second = g.instance(depth)
	case 1:
		second = first
	default:
		second = g.rename(first)
	}
	return append(append(program, first...), second...)
}

// g1 starts a generic defined type G[P any] and leaves it for setunder.
// G is kept as 1 and P as 2. sliced makes it []P.
const (
	g1     = "tname:1:G niltype named keep:1 univ:any tparam:1:P keep:2 load:1 load:2 settparams:1 "
	sliced = g1 + "load:2 slice setunder "
	fx     = "basic:2 param:1:x sig:1:0:0:0:0:0 "
	fy     = "basic:2 param:1:y sig:1:0:0:0:0:0 "
	method = "sig:0:0:0:0:0:0 func:1:M iface:1:0 "
	// h1 starts a second generic type H[Q any], kept as 3 with Q as 4,
	// in the package of G, and h2 in another package.
	h1 = "tname:1:H niltype named keep:3 univ:any tparam:1:Q keep:4 load:3 load:4 settparams:1 "
	h2 = "tname:2:H niltype named keep:3 univ:any tparam:1:Q keep:4 load:3 load:4 settparams:1 "
	// mutual makes H a struct with a *G[Q] and G a struct with a *H[P].
	mutual = "load:1 load:4 inst:1:0 pointer field:1:back:0 struct:1 setunder " +
		"load:1 load:3 load:2 inst:1:0 pointer field:1:next:0 struct:1 setunder "
	// unused is a new generic alias A[P any] = int.
	unused = "univ:any tparam:1:P basic:2 alias:1:A swap settparams:1 "
	// aliased makes a generic alias A[P any] = []P, kept as 1.
	aliased = "univ:any tparam:1:P keep:2 load:2 slice alias:1:A load:2 settparams:1 keep:1 "
	// lower is a struct with the field a of a package.
	lower = "basic:2 field:%d:a:0 struct:1 inst:1:1 "
)

// writtenGenerics are programs written by hand that leave an instance.
var writtenGenerics = []string{
	// A list of itself, and what it is under.
	g1 + "load:1 load:2 inst:1:0 pointer field:1:next:0 load:2 field:1:Value:0 struct:2 setunder basic:2 inst:1:0",
	g1 + "load:1 load:2 inst:1:0 pointer field:1:next:0 load:2 field:1:Value:0 struct:2 setunder basic:2 inst:1:0 under",
	sliced + "dup basic:2 inst:1:0 inst:1:0", sliced + "basic:2 inst:1:0 pointer",
	// A type that grows as it is expanded.
	g1 + "load:1 load:2 pointer inst:1:0 pointer field:1:next:0 struct:1 setunder basic:2 inst:1:0",
	g1 + "load:1 load:2 pointer inst:1:0 pointer field:1:next:0 struct:1 setunder basic:2 inst:1:0 under",
	// Not as many type arguments as type parameters, and what cannot
	// be instantiated.
	sliced + "basic:2 basic:17 inst:2:0", "tname:1:T basic:2 named basic:17 inst:1:0", sliced + "inst:0:0",
	"basic:2 basic:2 inst:1:0", "niltype basic:2 inst:1:0", "basic:2 slice basic:2 inst:1:0",
	g1 + "basic:2 inst:1:0", g1 + "basic:2 inst:1:0 under",
	// An instance of an instance.
	sliced + "basic:2 inst:1:0 basic:17 inst:1:0", sliced + "basic:2 inst:1:0 basic:17 inst:1:0 under",
	// Interfaces: a method with the generic type for a receiver gets the
	// instance, in a new interface where nothing else changes.
	g1 + "load:1 var:1:r load:2 param:1:x sig:1:0:0:1:0:0 func:1:M iface:1:0 setunder basic:2 inst:1:0",
	g1 + "load:1 var:1:r sig:0:0:0:1:0:0 func:1:M iface:1:0 setunder basic:2 inst:1:0",
	g1 + "load:1 var:1:r sig:0:0:0:1:0:0 func:1:M iface:1:0 implicit setunder basic:2 inst:1:0",
	g1 + "load:1 var:1:r sig:0:0:0:1:0:0 func:1:M basic:2 iface:1:1 implicit setunder basic:2 inst:1:0",
	g1 + "load:2 param:1:x sig:1:0:0:0:0:0 func:1:M iface:1:0 setunder basic:2 inst:1:0",
	g1 + "load:2 param:1:x sig:1:0:0:0:0:0 func:1:M univ:error iface:1:1 setunder basic:2 inst:1:0",
	g1 + "basic:2 var:1:r load:2 param:1:x sig:1:0:0:1:0:0 func:1:M iface:1:0 setunder basic:2 inst:1:0",
	g1 + "load:1 pointer var:1:r load:2 param:1:x sig:1:0:0:1:0:0 func:1:M iface:1:0 setunder basic:2 inst:1:0",
	g1 + "load:2 iface:0:1 setunder basic:2 inst:1:0", g1 + "load:2 iface:0:1 setunder univ:error inst:1:0",
	g1 + "load:2 iface:0:1 setunder univ:any tparam:1:Q inst:1:0",
	g1 + "load:2 basic:17 union:2:10 iface:0:1 setunder basic:2 inst:1:0",
	// Aliases.
	"univ:any tparam:1:P keep:2 load:2 slice alias:1:A load:2 settparams:1 basic:2 inst:1:0",
	"univ:any tparam:1:P keep:2 load:2 slice alias:1:A load:2 settparams:1 basic:2 basic:2 inst:2:0",
	"univ:any tparam:1:P keep:2 load:2 slice alias:1:A load:2 settparams:1 basic:2 inst:1:0 basic:17 inst:1:0",
	"univ:any tparam:1:P keep:2 load:2 alias:1:A load:2 settparams:1 alias:2:B load:2 settparams:1 basic:2 inst:1:0",
	"univ:any tparam:1:P keep:2 basic:2 alias:1:A load:2 settparams:1 basic:17 inst:1:0",
	"basic:2 alias:1:A basic:17 inst:1:0",
	"univ:any tparam:1:P keep:2 load:2 slice alias:1:A load:2 settparams:1 keep:3 " + g1 +
		"load:3 load:2 inst:1:0 field:1:f:0 struct:1 setunder basic:2 inst:1:0",
	// Function types.
	"univ:any tparam:1:P keep:2 load:2 param:1:x load:2 param:1: sig:1:1:0:0:0:1 basic:2 inst:1:0",
	"univ:any tparam:1:P sig:0:0:0:0:0:1 basic:2 inst:1:0",
	"univ:any tparam:1:P sig:0:0:0:0:0:1 basic:2 basic:2 inst:2:0", "sig:0:0:0:0:0:0 basic:2 inst:1:0",
	"tname:1:T basic:2 named var:1:t univ:any tparam:1:P sig:0:0:0:1:1:0 basic:2 inst:1:0",
	"tname:1:T basic:2 named var:1:t univ:any tparam:1:P keep:2 load:2 param:1:x sig:1:0:0:1:0:1 basic:2 inst:1:0",
	"univ:any tparam:1:P keep:2 load:2 slice param:1:x sig:1:0:1:0:0:1 basic:2 inst:1:0",
	"univ:any tparam:1:P keep:2 univ:any tparam:1:Q keep:3 load:3 param:1:x load:2 param:1:y sig:2:0:0:0:0:2 " +
		"basic:2 basic:17 inst:2:0",
	// The underlying type is the type argument.
	g1 + "load:2 setunder tname:1:N basic:17 named inst:1:0", g1 + "load:2 setunder basic:2 alias:1:A inst:1:0",
	g1 + "load:2 setunder dup basic:2 inst:1:0 inst:1:0", g1 + "load:2 setunder univ:any tparam:1:Q inst:1:0",
	g1 + "load:2 setunder tname:1:N niltype named inst:1:0", g1 + "load:2 setunder basic:2 inst:1:0 under",
	// A function type with type parameters in what is substituted gets
	// new ones, with their constraints substituted.
	g1 + "load:2 slice union:1:1 iface:0:1 implicit tparam:1:Q keep:3 load:2 param:1:x load:3 param:1:y " +
		"sig:2:0:0:0:0:1 setunder basic:2 inst:1:0",
	g1 + "univ:any tparam:1:Q keep:3 load:3 param:1:y sig:1:0:0:0:0:1 setunder basic:2 inst:1:0",
	g1 + "niltype tparam:1:Q keep:3 load:2 param:1:x sig:1:0:0:0:0:1 setunder basic:2 inst:1:0",
	g1 + "niltype tparam:1:Q keep:3 load:2 param:1:x sig:1:0:0:0:0:1 setunder basic:2 inst:1:0 under",
	// What has no type, and a generic type without type arguments.
	g1 + "niltype field:1:x:0 load:2 field:1:y:0 struct:2 setunder basic:2 inst:1:0",
	g1 + "load:2 param:1:x niltype param:1:y sig:2:0:0:0:0:0 setunder basic:2 inst:1:0",
	g1 + "load:1 field:1:f:0 load:2 field:1:g:0 struct:2 setunder basic:2 inst:1:0",
	g1 + "load:2 array:2 load:2 load:2 map basic:2 chan:1 load:2 chan:2 field:1:c:0 struct:1 param:1:x " +
		"sig:0:1:0:0:0:0 tuple:0 setunder basic:17 inst:1:0",
	g1 + "load:2 array:2 field:1:a:0 load:2 load:2 map field:1:m:0 load:2 chan:2 field:1:c:1 " +
		"basic:2 field:1:i:0 struct:4:x:::y setunder basic:17 inst:1:0",
	// A constraint that is an instance, and a variadic parameter that is
	// one.
	g1 + method + "setunder load:1 basic:2 inst:1:0 tparam:1:Q", sliced + "load:1 basic:2 inst:1:0 tparam:1:Q",
	sliced + "load:1 basic:2 inst:1:0 param:1:rest sig:1:0:1:0:0:0",
	g1 + "load:2 setunder load:1 basic:17 inst:1:0 param:1:rest sig:1:0:1:0:0:0",
	g1 + "load:2 setunder load:1 basic:2 inst:1:0 param:1:rest sig:1:0:1:0:0:0",
	// Two types that are inside each other are found again by the
	// context of the one that is expanded when they are of one package.
	g1 + h1 + mutual + "basic:2 inst:1:0", g1 + h2 + mutual + "basic:2 inst:1:0",
	g1 + h1 + mutual + "basic:2 inst:1:1", g1 + h2 + mutual + "basic:2 inst:1:1",
	// Go asserts for a function type with type parameters inside
	// another: in the type arguments of an instance, and when a type
	// argument gets there while a type is expanded.
	sliced + "univ:any tparam:1:Q load:1 univ:any tparam:1:P sig:0:0:0:0:0:1 inst:1:0 param:1:x sig:1:0:0:0:0:1 " +
		"keep:3 load:1 load:3 inst:1:0",
	g1 + h1 + "load:4 slice setunder load:1 load:3 univ:any tparam:1:R load:2 param:1:x sig:1:0:0:0:0:1 inst:1:0 " +
		"field:1:f:0 struct:1 setunder univ:any tparam:1:S sig:0:0:0:0:0:1 inst:1:0",
	g1 + h1 + "load:4 slice setunder load:1 load:3 univ:any tparam:1:R load:2 param:1:x sig:1:0:0:0:0:1 inst:1:0 " +
		"field:1:f:0 struct:1 setunder basic:2 inst:1:0",
	// A term whose type has a part without a type, and a function type
	// with type parameters of a receiver.
	sliced + "load:1 niltype field:1:f:0 struct:1 basic:2 union:2:00 iface:0:1 inst:1:0",
	"tname:1:T basic:2 named var:1:t univ:any tparam:1:R univ:any tparam:1:P sig:0:0:0:1:1:1 basic:2 inst:1:0",
	// A type parameter of a function type outside the function type is
	// not the new one that the function type gets.
	g1 + "univ:any tparam:1:Q keep:3 load:3 param:1:x load:2 param:1:y sig:2:0:0:0:0:1 field:1:f:0 " +
		"load:3 field:1:g:0 struct:2 setunder basic:2 inst:1:0",
	// An interface that nothing is put into stays the one it is, and
	// the methods of one that changes get it for a receiver.
	g1 + "basic:2 iface:0:1 implicit setunder basic:17 inst:1:0 under",
	g1 + "basic:2 basic:17 union:2:00 iface:0:1 implicit setunder basic:17 inst:1:0 under",
	g1 + "load:2 param:1:x sig:1:0:0:0:0:0 func:1:M load:2 iface:1:1 setunder basic:2 inst:1:0",
	g1 + "load:2 param:1:x sig:1:0:0:0:0:0 func:1:M load:2 iface:1:1 setunder basic:2 inst:1:0 under",
	g1 + "sig:0:0:0:0:0:0 func:1:M load:2 slice iface:1:1 setunder basic:2 inst:1:0 under",
	// Go panics for the type set of an interface that embeds a type
	// parameter, also when it is asked for again once an instance
	// beside it is expanded.
	sliced + "load:1 univ:any tparam:1:Q iface:0:1 load:1 basic:2 inst:1:1 union:2:00 iface:0:1 inst:1:1",
}

// two makes G[P any] []P and two instances of it with one type
// argument each, by the contexts first and second.
func two(first, second int, x, y string) string {
	return fmt.Sprintf("%sload:1 %s inst:1:%d load:1 %s inst:1:%d", sliced, x, first, y, second)
}

// writtenGenericPairs are programs written by hand that leave two types
// to compare. What the second is made of is recorded too: a context
// that knows the first gives it again for the second.
var writtenGenericPairs = []string{
	// The same and not the same.
	two(0, 0, "basic:2", "basic:2"), two(0, 0, "basic:2", "basic:17"), sliced + "load:1 basic:2 inst:1:0 load:1",
	sliced + "dup basic:2 inst:1:0 inst:1:0 load:1 basic:2 inst:1:0",
	sliced + "tname:1:G niltype named keep:3 univ:any tparam:1:P keep:4 load:3 load:4 settparams:1 load:4 slice setunder " +
		"load:1 basic:2 inst:1:0 load:3 basic:2 inst:1:0",
	sliced + "load:1 basic:2 inst:1:0 keep:3 basic:17 inst:1:0 load:1 basic:17 inst:1:0",
	sliced + "load:1 basic:2 inst:1:0 keep:3 basic:17 inst:1:0 load:3 basic:17 inst:1:0",
	sliced + "load:1 basic:2 basic:2 inst:2:0 load:1 basic:2 inst:1:0",
	// The tags of a type argument count where tags do not.
	two(0, 0, "basic:2 field:1:A:0 struct:1:x", "basic:2 field:1:A:0 struct:1:y"),
	two(0, 0, "basic:2 field:1:A:0 struct:1:x", "basic:2 field:1:A:0 struct:1:x"),
	sliced + "load:1 basic:2 field:1:A:0 struct:1:x inst:1:0 field:1:f:0 struct:1 " +
		"load:1 basic:2 field:1:A:0 struct:1:y inst:1:0 field:1:f:0 struct:1",
	// A context gives the first instance again when the second is
	// identical and written the same but for what does not count.
	two(1, 1, fx, fy), two(1, 2, fx, fy), two(0, 0, fx, fy), two(1, 0, fx, fy), two(1, 1, fx, "basic:17 param:1:y sig:1:0:0:0:0:0"),
	two(1, 1, "univ:byte", "basic:8"), two(1, 1, "basic:2 alias:1:A", "basic:2"),
	two(1, 1, "basic:2 alias:1:A", "basic:2 alias:1:A"), two(1, 1, "basic:2 alias:1:A", "basic:2 alias:2:A"),
	two(1, 1, "basic:2 array:-1", "basic:2 array:3"), two(1, 1, "basic:2 array:3", "basic:2 array:3"),
	two(1, 1, method, method+"iface:0:1"), two(1, 1, method+"iface:0:1", method),
	two(1, 1, "basic:2 basic:17 union:2:00 iface:0:1 implicit", "basic:2 basic:17 union:2:00 iface:0:1"),
	two(1, 1, "basic:2 basic:17 union:2:00 iface:0:1", "basic:17 basic:2 union:2:00 iface:0:1"),
	two(1, 1, "basic:2 basic:17 union:2:10 iface:0:1", "basic:17 basic:2 union:2:01 iface:0:1"),
	two(1, 1, "basic:2 basic:17 union:2:00 iface:0:1", "basic:17 basic:2 union:2:01 iface:0:1"),
	two(1, 1, "basic:2 basic:17 union:2:00", "basic:17 basic:2 union:2:00"),
	two(1, 1, "basic:2 basic:17 union:2:00 "+fx+"field:1:f:0 struct:1 pointer iface:0:2",
		"basic:17 basic:2 union:2:00 "+fy+"field:1:f:0 struct:1 pointer iface:0:2"),
	two(1, 1, fx+"field:1:f:0 struct:1:t", fy+"field:1:f:0 struct:1:t"),
	two(1, 1, fx+"field:1:f:0 struct:1", fy+"field:1:f:1 struct:1"),
	two(1, 1, fx+"basic:2 map chan:1", fy+"basic:2 map chan:1"), two(1, 1, fx+"basic:2 map chan:1", fy+"basic:2 map chan:2"),
	two(1, 1, fx+"param:1:a tuple:1", fy+"param:1:b tuple:1"),
	two(1, 1, fx+"param:1:a "+fx+"param:1: sig:1:1:0:0:0:0", fy+"param:1:b "+fy+"param:1:c sig:1:1:0:0:0:0"),
	two(1, 1, fx+"slice param:1:a sig:1:0:1:0:0:0", fy+"slice param:1:a sig:1:0:0:0:0:0"),
	// Type parameters of a function type are written by their place,
	// and a constraint once for neighbours that share it.
	two(1, 1, "univ:any tparam:1:P keep:5 load:5 param:1:x sig:1:0:0:0:0:1", "univ:any tparam:1:Q keep:5 load:5 param:1:y sig:1:0:0:0:0:1"),
	two(1, 1, method+"keep:5 tparam:1:P load:5 tparam:1:Q "+fx+"param:1:a sig:1:0:0:0:0:2",
		method+"keep:5 tparam:1:P "+method+"tparam:1:Q "+fy+"param:1:a sig:1:0:0:0:0:2"),
	two(1, 1, method+"keep:5 tparam:1:P load:5 tparam:1:Q "+fx+"param:1:a sig:1:0:0:0:0:2",
		method+"keep:5 tparam:1:P load:5 tparam:1:Q "+fy+"param:1:a sig:1:0:0:0:0:2"),
	two(1, 1, "basic:2 "+fx+"field:1:f:0 struct:1 union:2:00 iface:0:1 tparam:1:P sig:0:0:0:0:0:1",
		"basic:2 "+fy+"field:1:f:0 struct:1 union:2:00 iface:0:1 tparam:1:P sig:0:0:0:0:0:1"),
	two(1, 1, "univ:any tparam:1:P univ:any tparam:1:Q sig:0:0:0:0:0:1 param:1:x sig:1:0:0:0:0:1",
		"univ:any tparam:1:P univ:any tparam:1:Q sig:0:0:0:0:0:1 param:1:x sig:1:0:0:0:0:1"),
	two(1, 1, "niltype tparam:1:P niltype tparam:1:Q sig:0:0:0:0:0:2", "niltype tparam:1:P niltype tparam:1:Q sig:0:0:0:0:0:2"),
	two(1, 1, "niltype tparam:1:P univ:any tparam:1:Q sig:0:0:0:0:0:2", "niltype tparam:1:P univ:any tparam:1:Q sig:0:0:0:0:0:2"),
	two(1, 1, "niltype param:1:x sig:1:0:0:0:0:0", "niltype param:1:x sig:1:0:0:0:0:0"),
	// An instance is told apart by what it is: two that are identical
	// are two type arguments.
	two(1, 1, "load:1 "+fx+"inst:1:0", "load:1 "+fy+"inst:1:0"), two(1, 1, "load:1 "+fx+"inst:1:1", "load:1 "+fy+"inst:1:1"),
	// Aliases and function types by a context.
	"univ:any tparam:1:P keep:2 load:2 slice alias:1:A load:2 settparams:1 keep:1 " + fx + "inst:1:1 load:1 " + fy + "inst:1:1",
	"univ:any tparam:1:P keep:2 load:2 slice alias:1:A load:2 settparams:1 keep:1 " + fx + "inst:1:1 load:1 " + fy + "inst:1:2",
	"univ:any tparam:1:P keep:2 load:2 param:1:a sig:1:0:0:0:0:1 keep:1 " + fx + "inst:1:1 load:1 " + fy + "inst:1:1",
	"univ:any tparam:1:P keep:2 load:2 param:1:a sig:1:0:0:0:0:1 keep:1 " + fx + "inst:1:1 load:1 " + fy + "inst:1:2",
	// What an instance is made from is told apart by what it is, also
	// where two are written the same.
	"univ:any tparam:1:P keep:2 load:2 slice alias:1:A load:2 settparams:1 basic:2 inst:1:1 " +
		"univ:any tparam:1:P keep:2 load:2 slice alias:1:A load:2 settparams:1 basic:2 inst:1:1",
	"univ:any tparam:1:P keep:2 load:2 param:1:a sig:1:0:0:0:0:1 basic:2 inst:1:1 " +
		"univ:any tparam:1:P keep:2 load:2 param:1:a sig:1:0:0:0:0:1 basic:2 inst:1:1",
	// An interface that is implicit is written as one, an alias by its
	// name and with its type arguments.
	two(1, 1, "sig:0:0:0:0:0:0 func:1:M basic:2 iface:1:1 implicit", "sig:0:0:0:0:0:0 func:1:M basic:2 iface:1:1"),
	two(1, 1, "basic:2 alias:1:A", "basic:2 alias:1:B"),
	two(1, 1, unused+"basic:2 inst:1:0", unused+"basic:17 inst:1:0"),
	two(1, 1, unused+"basic:2 inst:1:0", unused+"basic:2 inst:1:0"),
	// The fields of two packages are written the same, so a context
	// has more than one instance for what is written.
	sliced + "load:1 " + fmt.Sprintf(lower, 1) + "load:1 " + fmt.Sprintf(lower, 2) + "load:1 " + fmt.Sprintf(lower, 2),
	sliced + "load:1 " + fmt.Sprintf(lower, 1) + "load:1 " + fmt.Sprintf(lower, 2) + "load:1 " + fmt.Sprintf(lower, 3) +
		"load:1 " + fmt.Sprintf(lower, 3),
	sliced + "load:1 " + fmt.Sprintf(lower, 1) + "load:1 " + fmt.Sprintf(lower, 2) + "load:1 " + fmt.Sprintf(lower, 3) +
		"load:1 " + fmt.Sprintf(lower, 1),
	sliced + "load:1 " + fmt.Sprintf(lower, 1) + "load:1 " + fmt.Sprintf(lower, 2),
	// An instance of a type without type parameters stays what it is
	// in a function type that is compared.
	"tname:1:N basic:2 named basic:17 inst:1:0 keep:1 univ:any tparam:1:P load:1 param:1:x sig:1:0:0:0:0:1 " +
		"univ:any tparam:1:Q load:1 param:1:x sig:1:0:0:0:0:1",
	// An instance inside what is expanded is found again there.
	g1 + "load:1 " + fx + "inst:1:0 field:1:a:0 load:1 " + fy + "inst:1:0 field:1:b:0 load:2 field:1:c:0 struct:3 " +
		"setunder basic:2 inst:1:0 dup",
	g1 + "load:1 load:2 inst:1:0 pointer field:1:a:0 struct:1 setunder load:1 basic:2 inst:1:0 dup under",
	// Function types with type parameters over instances.
	sliced + "univ:any tparam:1:P keep:3 load:1 load:3 inst:1:0 param:1:x sig:1:0:0:0:0:1 " +
		"univ:any tparam:1:Q keep:4 load:1 load:4 inst:1:0 param:1:x sig:1:0:0:0:0:1",
	sliced + "univ:any tparam:1:P keep:3 load:1 load:3 inst:1:0 param:1:x sig:1:0:0:0:0:1 " +
		"univ:any tparam:1:Q keep:4 load:1 basic:2 inst:1:0 param:1:x sig:1:0:0:0:0:1",
	sliced + "univ:any tparam:1:P keep:3 load:1 load:3 slice inst:1:0 param:1:x sig:1:0:0:0:0:1 " +
		"univ:any tparam:1:Q keep:4 load:1 load:4 inst:1:0 param:1:x sig:1:0:0:0:0:1",
	aliased +
		"univ:any tparam:1:P keep:3 load:1 load:3 inst:1:0 param:1:x sig:1:0:0:0:0:1 " +
		"univ:any tparam:1:Q keep:4 load:1 load:4 inst:1:0 param:1:x sig:1:0:0:0:0:1",
	aliased +
		"univ:any tparam:1:P keep:3 load:1 load:3 inst:1:0 param:1:x sig:1:0:0:0:0:1 " +
		"univ:any tparam:1:Q keep:4 load:4 slice param:1:x sig:1:0:0:0:0:1",
	// A constraint that is an instance of a generic interface.
	g1 + "load:2 param:1:x sig:1:0:0:0:0:0 func:1:M iface:1:0 setunder " +
		"load:1 basic:2 inst:1:0 tparam:1:P keep:3 load:3 param:1:x sig:1:0:0:0:0:1 " +
		"load:1 basic:2 inst:1:0 tparam:1:Q keep:4 load:4 param:1:x sig:1:0:0:0:0:1",
	g1 + "load:2 param:1:x sig:1:0:0:0:0:0 func:1:M iface:1:0 setunder " +
		"load:1 basic:2 inst:1:0 tparam:1:P keep:3 load:3 param:1:x sig:1:0:0:0:0:1 " +
		"load:1 basic:17 inst:1:0 tparam:1:Q keep:4 load:4 param:1:x sig:1:0:0:0:0:1",
	// An instance of an alias in a function type with type parameters
	// is what it stands for.
	aliased + "univ:any tparam:1:T load:1 basic:2 inst:1:1 param:1:x sig:1:0:0:0:0:1 " +
		"univ:any tparam:1:T load:1 basic:17 inst:1:1 param:1:x sig:1:0:0:0:0:1",
	aliased + "univ:any tparam:1:T load:1 basic:2 inst:1:1 param:1:x sig:1:0:0:0:0:1 " +
		"univ:any tparam:1:T basic:2 slice param:1:x sig:1:0:0:0:0:1",
	aliased + "univ:any tparam:1:T keep:5 load:1 load:5 inst:1:1 param:1:x sig:1:0:0:0:0:1 " +
		"univ:any tparam:1:T load:1 basic:2 inst:1:1 param:1:x sig:1:0:0:0:0:1",
	aliased + "univ:any tparam:1:T keep:5 load:1 load:5 inst:1:1 param:1:x sig:1:0:0:0:0:1 " +
		"univ:any tparam:1:T keep:5 load:1 load:5 pointer inst:1:1 param:1:x sig:1:0:0:0:0:1",
	// A type parameter in a type argument is told apart by what it is.
	two(1, 1, "univ:any tparam:1:Q keep:5 pointer", "load:5 pointer"),
	two(1, 1, "univ:any tparam:1:Q pointer", "univ:any tparam:1:Q pointer"),
}

// instance records every observation of a program that leaves an
// instance.
func (r *recorder) instance(program []string) {
	r.within = "generics"
	r.types(program)
	r.record("inst", program, observeInst)
	r.within = ""
	r.validated(program)
}

// instancePair records the comparison of the two types a program
// leaves, and what the second is made of: a context may have found it
// to be the first.
func (r *recorder) instancePair(program []string) {
	r.within = "generics"
	r.record("same", program, observeSame)
	r.record("inst", program, observeInst)
	r.within = ""
}

// fixedGenerics records the programs of instances that every recording
// has.
func (r *recorder) fixedGenerics() {
	for _, program := range writtenGenerics {
		r.instance(strings.Fields(program))
	}
	for _, program := range writtenGenericPairs {
		r.instancePair(strings.Fields(program))
	}
}

// explain prints what Go panicked for and where in go/types, when the
// environment asks for it with GOFIXTURES_WHY.
func explain(cause any) {
	if os.Getenv("GOFIXTURES_WHY") == "" {
		return
	}
	fmt.Fprintln(os.Stderr, cause)
	for _, line := range strings.Split(string(debug.Stack()), "\n") {
		if strings.Contains(line, "go/types.") {
			fmt.Fprintln(os.Stderr, line)
		}
	}
}
