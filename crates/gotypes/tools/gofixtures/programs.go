package main

import (
	"fmt"
	"go/types"
	"strings"
)

// fixed returns the programs of types that every recording has: every
// object of the universe and of package unsafe, every basic type, and
// programs written by hand for what random programs rarely make.
func fixed() [][]string {
	var programs [][]string
	for _, name := range types.Universe.Names() {
		programs = append(programs, []string{"univobj:" + name}, []string{"univobj:" + name, "typeof"})
	}
	for _, name := range types.Unsafe.Scope().Names() {
		programs = append(programs, []string{"unsafeobj:" + name}, []string{"unsafeobj:" + name, "typeof"})
	}
	for kind := range types.Typ {
		programs = append(programs, []string{fmt.Sprint("basic:", kind)})
		programs = append(programs, []string{fmt.Sprint("basic:", kind), "tname:1:T", "swap", "named"})
	}
	for _, program := range written {
		programs = append(programs, strings.Fields(program))
	}
	return programs
}

// written are programs written by hand.
var written = []string{
	// A list that points to itself.
	"tname:1:List niltype named dup pointer field:1:next:0 basic:2 field:1:Value:0 struct:2 setunder",
	"tname:1:List niltype named",
	"tname:1:List niltype named obj",
	"tname:1:List niltype named dup pointer field:1:next:0 struct:1 setunder obj declare",
	// The package of the first unexported field is named once.
	"basic:2 field:2:x:0 basic:2 field:2:y:0 struct:2 field:1:in:0 basic:17 field:1:s:0 struct:2",
	"basic:2 field:1:X:0 basic:2 field:2:y:0 struct:2 slice",
	"basic:2 field:3:x:0 struct:1",
	// Tags, and fewer tags than fields.
	"basic:2 field:1:A:0 basic:17 field:1:B:0 basic:1 field:1:C:1 struct:3:json%3a\"a\":",
	"basic:2 field:1:A:0 basic:17 field:1:B:0 struct:2::x%20y",
	"basic:2 field:1:A:0 struct:1:a:b",
	"basic:2 field:1:A:0 basic:2 field:1:A:0 struct:2",
	"basic:2 field:1:a:0 basic:2 field:2:a:0 struct:2",
	"basic:2 field:1:_:0 basic:2 field:1:_:0 struct:2",
	"basic:2 field:0:x:0 basic:2 field:3:x:0 struct:2", "basic:2 field:1:X:0 basic:2 field:2:X:0 struct:2",
	"basic:2 field:1:x:0 basic:2 field:1:y:0 basic:2 field:2:x:0 basic:2 field:1:x:0 struct:4",
	"basic:2 field:1:x:0 basic:2 field:1:X:0 basic:2 field:0:x:0 struct:3",
	"struct:0",
	// Channels of channels.
	"basic:2 chan:2 chan:0", "basic:2 chan:0 chan:2", "basic:2 chan:2 chan:1", "basic:2 chan:1 chan:0",
	"basic:2 chan:2 alias:1:R chan:0",
	// Function types.
	"sig:0:0:0:0:0:0", "basic:2 param:1:x sig:1:0:0:0:0:0", "basic:2 param:0: sig:0:1:0:0:0:0",
	"basic:2 param:1:x basic:17 param:1:y sig:0:2:0:0:0:0", "basic:2 param:1:n sig:0:1:0:0:0:0",
	"basic:2 param:1:a basic:17 slice param:1:rest sig:2:0:1:0:0:0",
	"basic:17 param:1:s sig:1:0:1:0:0:0", "basic:8 slice alias:1:B param:1:s sig:1:0:1:0:0:0",
	"basic:2 param:1:x sig:1:0:1:0:0:0", "sig:0:0:1:0:0:0",
	"niltype param:1:x sig:1:0:0:0:0:0", "niltype var:1:x", "niltype field:1:x:0 struct:1",
	"basic:2 basic:2 map param:1:m sig:1:0:1:0:0:0", "tname:1:T niltype named param:1:x sig:1:0:1:0:0:0",
	"tname:1:S basic:2 slice named param:1:s sig:1:0:1:0:0:0", "basic:2 pointer param:1:p sig:1:0:1:0:0:0",
	// Tuples.
	"basic:2 slice param:0:x tuple:1", "basic:2 param:0: basic:17 param:1:s tuple:2", "tuple:0",
	// Functions and methods.
	"sig:0:0:0:0:0:0 func:1:F", "sig:0:0:0:0:0:0 func:1:F declare", "sig:0:0:0:0:0:0 func:0:f",
	"niltype func:1:F", "sig:0:0:0:0:0:0 func:3:F",
	"tname:1:T basic:2 named var:1:t sig:0:0:0:1:0:0 func:1:M",
	"tname:1:T basic:2 named pointer var:1:t sig:0:0:0:1:0:0 func:1:m",
	"sig:0:0:0:0:0:0 func:1:M iface:1:0 var:1: sig:0:0:0:1:0:0 func:1:N",
	"tname:1:T basic:2 named sig:0:0:0:0:0:0 func:1:M addmethod sig:0:0:0:0:0:0 func:1:M addmethod " +
		"sig:0:0:0:0:0:0 func:1:_ addmethod sig:0:0:0:0:0:0 func:1:_ addmethod",
	"tname:1:T basic:2 named sig:0:0:0:0:0:0 func:2:M addmethod",
	"tname:0:T basic:2 named sig:0:0:0:0:0:0 func:0:M addmethod",
	"tname:1:T basic:2 named sig:0:0:0:0:0:0 func:0:M addmethod",
	"tname:0:T basic:2 named sig:0:0:0:0:0:0 func:1:M addmethod",
	"basic:2 slice sig:0:0:0:0:0:0 func:1:m addmethod",
	// Interfaces: the methods are sorted, and get a receiver.
	"sig:0:0:0:0:0:0 func:1:m dup iface:1:0 swap",
	"basic:2 var:1:r sig:0:0:0:1:0:0 func:1:m dup iface:1:0 swap",
	"sig:0:0:0:0:0:0 func:1:m dup sig:0:0:0:0:0:0 func:1:n iface:2:0 swap",
	"sig:0:0:0:0:0:0 func:1:b sig:0:0:0:0:0:0 func:1:B sig:0:0:0:0:0:0 func:2:a sig:0:0:0:0:0:0 func:1:a " +
		"sig:0:0:0:0:0:0 func:1:A iface:5:0",
	"sig:0:0:0:0:0:0 func:1:M iface:1:0 dup pick:0 univ:error iface:0:2",
	"iface:0:0", "univ:error iface:0:1", "basic:2 iface:0:1 implicit",
	"basic:2 basic:17 iface:0:2 implicit", "sig:0:0:0:0:0:0 func:1:M basic:2 iface:1:1 implicit",
	"univ:comparable under", "univ:comparable", "univ:any", "univ:any under", "univ:error under",
	"univ:comparable iface:0:1", "niltype func:1:M iface:1:0",
	// Unions.
	"basic:2 basic:17 union:2:10", "basic:2 union:1:0", "union:0:", "basic:2 basic:17 union:2:01 iface:0:1",
	// Type parameters.
	"univ:any tparam:1:P", "basic:2 tparam:1:P", "niltype tparam:1:P", "univ:any tparam:1:int",
	"univ:any tparam:1:P obj", "basic:2 tparam:1:P obj", "univ:any tparam:1:P tparam:1:Q",
	"univ:any tparam:1:P basic:2 setconstraint", "univ:any tparam:1:P alias:1:A tparam:1:Q",
	"basic:0 tparam:1:P", "basic:2 basic:17 union:2:10 tparam:1:P",
	"univ:any tparam:1:P univ:any tparam:1:Q basic:2 tparam:1:R sig:0:0:0:0:0:3",
	"univ:any tparam:1:P univ:comparable tparam:1:Q univ:comparable tparam:1:R niltype tparam:1:S " +
		"niltype tparam:1:U univ:any tparam:1:V sig:0:0:0:0:0:6",
	"univ:any tparam:1:P dup param:1:x sig:1:0:0:0:0:1",
	"univ:any tparam:1:P dup dup sig:0:0:0:0:0:2",
	"univ:any tparam:1:P sig:0:0:0:0:1:0",
	"tname:1:T basic:2 named var:1:t univ:any tparam:1:P sig:0:0:0:1:1:0 func:1:M",
	"tname:1:G niltype named univ:any tparam:1:P univ:any tparam:1:Q settparams:2 dup obj",
	"tname:1:G niltype named univ:any tparam:1:P settparams:1 pick:0 pointer field:1:f:0 struct:1 setunder",
	"tname:1:G niltype named univ:any tparam:1:P settparams:1 obj declare",
	"basic:2 slice alias:1:A univ:any tparam:1:P settparams:1", "basic:2 slice alias:1:A univ:any tparam:1:P settparams:1 obj",
	"basic:2 univ:any tparam:1:P settparams:1",
	// A type parameter is bound once.
	"tname:1:B basic:2 named niltype tparam:1:P tname:1:A basic:2 named pick:1 settparams:1 swap pick:2 swap settparams:1",
	"tname:1:B basic:2 named niltype tparam:1:P tname:1:A basic:2 named pick:1 settparams:1 swap",
	"niltype tparam:1:P dup sig:0:0:0:0:0:2",
	// Aliases and defined types of each other.
	"basic:2 slice basic:2 setunder", "basic:2 alias:1:A basic:2 setunder",
	"basic:2 alias:1:A alias:2:B", "basic:2 alias:1:A alias:2:B obj", "basic:2 alias:1:A alias:2:B under",
	"tname:1:T basic:2 named alias:1:A tname:1:U swap named", "tname:1:T basic:2 named tname:1:U swap named",
	"tname:1:T basic:2 alias:1:A named", "tname:1:T basic:2 alias:1:A named under",
	"tname:1:T niltype named basic:2 alias:1:A setunder under",
	"tname:1:T niltype named tname:1:U basic:2 named setunder",
	"tname:1:T niltype named under", "tname:1:T niltype named pointer",
	"tname:1:T niltype named dup alias:1:A alias:1:B obj",
	"tname:1:T basic:2 named obj declare", "tname:2:T basic:2 named obj declare", "tname:0:T basic:2 named obj",
	"tname:3:T basic:2 named obj declare", "tname:1:t basic:2 named obj", "basic:2 alias:1:A obj declare",
	"tname:1:T", "tname:1:T dup basic:2 named typeof",
	// Other objects.
	"basic:2 var:1:x", "basic:2 var:1:x declare", "basic:2 var:2:X declare", "basic:2 var:0:x", "basic:2 param:1:",
	"basic:2 field:1:f:0", "basic:2 field:1:int:1", "basic:20 const:1:c:5", "basic:2 const:2:C:5 declare",
	"basic:20 const:0:zero:0", "basic:2 const:1:c:42", "basic:2 const:1:c:42 typeof",
	"pkgname:1:b:2", "pkgname:1:x:2", "pkgname:1:c:3", "pkgname:1:.:2", "label:1:L", "label:0:L",
	"basic:2 var:1:any", "univ:any var:1:x", "univ:error slice var:1:errs",
	"basic:18 pointer", "basic:18 var:1:p", "unsafeobj:Pointer typeof slice",
}

var (
	lowerNames = []string{"x", "y", "next", "f", "int", "any", "_", "é"}
	upperNames = []string{"X", "Value", "T", "Élan", "Pointer"}
	tags       = []string{"", "", "", `json:"a"`, "a b", "x,y", "é\n"}
)

func (r *recorder) pick(list []string) string { return list[r.random.IntN(len(list))] }

// name returns a random name, of a package other than none if it is not
// exported: Go names the package of an unexported field.
func (r *recorder) name() (pkg int, name string) {
	if r.random.IntN(2) == 0 {
		return r.random.IntN(4), r.pick(upperNames)
	}
	return 1 + r.random.IntN(3), r.pick(lowerNames)
}

// leaf returns a program that makes a type of no other type.
func (r *recorder) leaf() []string {
	switch r.random.IntN(8) {
	case 0:
		return []string{"univ:" + r.pick([]string{"byte", "rune", "error", "any", "comparable"})}
	case 1:
		return []string{"iface:0:0"}
	case 2:
		pkg, name := r.name()
		return []string{fmt.Sprintf("tname:%d:%s", pkg, escape(name)), "niltype", "named"}
	}
	return []string{fmt.Sprint("basic:", r.random.IntN(len(types.Typ)))}
}

// signature returns a program that makes a function type. With recv the
// function has a receiver.
func (r *recorder) signature(depth int, recv bool) []string {
	var program []string
	receiver, tparams := 0, 0
	if recv {
		program = append(program, r.typ(depth)...)
		program = append(program, "var:1:"+r.pick([]string{"", "r"}))
		receiver = 1
	} else if r.random.IntN(6) == 0 {
		tparams = 1 + r.random.IntN(3)
		for range tparams {
			program = append(program, r.typeParam(depth)...)
		}
	}
	params, results := r.random.IntN(3), r.random.IntN(3)
	variadic := 0
	for i := range params + results {
		program = append(program, r.typ(depth)...)
		if i == params-1 && r.random.IntN(3) == 0 {
			program = append(program, "slice")
			variadic = 1
		}
		name := ""
		if r.random.IntN(2) == 0 {
			name = r.pick(lowerNames)
		}
		program = append(program, "param:1:"+escape(name))
	}
	return append(program, fmt.Sprintf("sig:%d:%d:%d:%d:0:%d", params, results, variadic, receiver, tparams))
}

// typeParam returns a program that makes a type parameter.
func (r *recorder) typeParam(depth int) []string {
	var program []string
	switch r.random.IntN(4) {
	case 0:
		program = []string{"univ:any"}
	case 1:
		program = []string{"univ:comparable"}
	default:
		program = r.typ(depth)
	}
	return append(program, "tparam:1:"+escape(r.pick(append(upperNames, "int", "P", "Q"))))
}

// fields returns a program that makes count fields.
func (r *recorder) fields(depth, count int) []string {
	var program []string
	used := map[string]bool{}
	for range count {
		pkg, name := r.name()
		for used[name] {
			pkg, name = r.name()
			name += "1"
		}
		used[name] = name != "_"
		program = append(program, r.typ(depth)...)
		program = append(program, fmt.Sprintf("field:%d:%s:%d", pkg, escape(name), r.random.IntN(4)/3))
	}
	return program
}

// typ returns a random program that makes a type.
func (r *recorder) typ(depth int) []string {
	if depth <= 0 {
		return r.leaf()
	}
	depth--
	one := func(word string) []string { return append(r.typ(depth), word) }
	switch r.random.IntN(16) {
	case 0:
		return one(fmt.Sprint("array:", r.random.IntN(5)-1))
	case 1:
		return one("slice")
	case 2:
		return one("pointer")
	case 3:
		return append(r.typ(depth), one("map")...)
	case 4:
		return one(fmt.Sprint("chan:", r.random.IntN(3)))
	case 5:
		count := r.random.IntN(4)
		word := fmt.Sprint("struct:", count)
		for range r.random.IntN(count + 1) {
			word += ":" + escape(r.pick(tags))
		}
		return append(r.fields(depth, count), word)
	case 6:
		return r.signature(depth, false)
	case 7:
		methods, embeddeds := r.random.IntN(3), r.random.IntN(3)
		var program []string
		used := map[string]bool{}
		for range methods {
			pkg, name := r.name()
			for used[name] {
				name += "1"
			}
			used[name] = true
			program = append(program, r.signature(depth, r.random.IntN(8) == 0)...)
			program = append(program, fmt.Sprintf("func:%d:%s", pkg, escape(name)))
		}
		for range embeddeds {
			program = append(program, r.typ(depth)...)
		}
		program = append(program, fmt.Sprintf("iface:%d:%d", methods, embeddeds))
		if r.random.IntN(4) == 0 {
			program = append(program, "implicit")
		}
		return program
	case 8:
		pkg, name := r.name()
		program := []string{fmt.Sprintf("tname:%d:%s", pkg, escape(name))}
		program = append(program, r.typ(depth)...)
		program = append(program, "named")
		if r.random.IntN(4) == 0 {
			program = append(program, r.typeParam(depth)...)
			program = append(program, "settparams:1")
		}
		return program
	case 9:
		// A defined type that is used in its own underlying type.
		pkg, name := r.name()
		program := []string{fmt.Sprintf("tname:%d:%s", pkg, escape(name)), "niltype", "named", "dup"}
		program = append(program, r.pick([]string{"pointer", "slice", "chan:0"}))
		program = append(program, "field:1:link:0")
		program = append(program, r.fields(depth, 1)...)
		return append(program, "struct:2", "setunder")
	case 10:
		pkg, name := r.name()
		return one(fmt.Sprintf("alias:%d:%s", pkg, escape(name)))
	case 11:
		return r.typeParam(depth)
	case 12:
		count := 1 + r.random.IntN(3)
		var program []string
		tildes := ""
		for range count {
			program = append(program, r.typ(depth)...)
			tildes += fmt.Sprint(r.random.IntN(2))
		}
		return append(program, fmt.Sprintf("union:%d:%s", count, tildes))
	case 13:
		return one("under")
	}
	return r.leaf()
}

// program returns a random program that makes a type or an object.
func (r *recorder) program() []string {
	depth := 1 + r.random.IntN(4)
	pkg, name := r.name()
	object := func(word string, args ...any) []string {
		program := append(r.typ(depth), fmt.Sprintf(word, args...))
		if pkg != 0 && r.random.IntN(3) == 0 {
			program = append(program, "declare")
		}
		return program
	}
	switch r.random.IntN(16) {
	case 0:
		return object("var:%d:%s", pkg, escape(name))
	case 1:
		return object("param:%d:%s", pkg, escape(name))
	case 2:
		return object("field:%d:%s:%d", pkg, escape(name), r.random.IntN(2))
	case 3:
		return object("const:%d:%s:7", pkg, escape(name))
	case 4:
		program := append(r.signature(depth, r.random.IntN(3) == 0), fmt.Sprintf("func:%d:%s", pkg, escape(name)))
		if pkg != 0 && r.random.IntN(3) == 0 {
			program = append(program, "declare")
		}
		return program
	case 5:
		program := r.typ(depth)
		last := program[len(program)-1]
		if last == "named" || strings.HasPrefix(last, "alias:") || strings.HasPrefix(last, "tparam:") ||
			last == "setunder" || strings.HasPrefix(last, "settparams:") {
			program = append(program, "obj")
			if r.random.IntN(2) == 0 && !strings.Contains(program[0], ":0:") {
				program = append(program, "declare")
			}
		}
		return program
	case 6:
		return []string{fmt.Sprintf("pkgname:1:%s:%d", escape(name), 1+r.random.IntN(3))}
	}
	return r.typ(depth)
}
