package main

import (
	"errors"
	"fmt"
	"go/types"
	"math/rand/v2"
	"runtime/debug"
	"strings"
	"unsafe"
)

//go:linkname implementsWhy go/types.(*Checker).implements
func implementsWhy(check *types.Checker, V, T types.Type, constraint bool, cause *string) bool

//go:linkname assertableWhy go/types.(*Checker).assertableTo
func assertableWhy(check *types.Checker, V, T types.Type, cause *string) bool

//go:linkname commonUnder go/types.commonUnder
func commonUnder(t types.Type, cond func(t, u types.Type) unsafe.Pointer) (types.Type, unsafe.Pointer)

//go:linkname formatTypeError go/types.(*typeError).format
func formatTypeError(err unsafe.Pointer, check *types.Checker) string

// implKinds are the records of the implements part.
var implKinds = map[string]bool{"impl": true, "sat": true, "assert": true, "core": true, "valid": true}

// verdict writes an answer of yes or no and the cause of a no.
func verdict(ok bool, cause string) string {
	if ok {
		return "true"
	}
	return "false " + cause
}

// observeImpl runs a program and returns whether the type under the
// top implements the type on top, or satisfies it as a constraint, as
// the checker asks it, with the cause the checker would report, and
// what Implements or Satisfies says where the type on top has an
// interface under it.
func observeImpl(what string, program []string) (answer string) {
	defer func() {
		if recover() != nil {
			answer = "panic"
		}
	}()
	asked := (&fresh{program: program, pair: true}).run()
	if _, ok := asked.top.(types.Type); !ok || asked.under == nil {
		return skipped
	}
	constraint := what == "sat"
	inner := asked.ask(func(t types.Type, _ *machine) string {
		cause := ""
		return verdict(implementsWhy(nil, asked.under, t, constraint, &cause), cause)
	})
	public := asked.ask(func(t types.Type, _ *machine) string {
		iface, ok := t.Underlying().(*types.Interface)
		switch {
		case !ok:
			return "-"
		case constraint:
			return fmt.Sprint(types.Satisfies(asked.under, iface))
		}
		return fmt.Sprint(types.Implements(asked.under, iface))
	})
	return public + " " + inner
}

// observeAssert runs a program and returns whether a value of the
// interface on top can be asserted to have the type under it, as the
// checker asks it with its cause, and what AssertableTo says where the
// type on top has an interface under it.
func observeAssert(_ string, program []string) (answer string) {
	defer func() {
		if recover() != nil {
			answer = "panic"
		}
	}()
	asked := (&fresh{program: program, pair: true}).run()
	if _, ok := asked.top.(types.Type); !ok || asked.under == nil {
		return skipped
	}
	inner := asked.ask(func(t types.Type, _ *machine) string {
		cause := ""
		return verdict(assertableWhy(nil, t, asked.under, &cause), cause)
	})
	public := asked.ask(func(t types.Type, _ *machine) string {
		iface, ok := t.Underlying().(*types.Interface)
		if !ok {
			return "-"
		}
		return fmt.Sprint(types.AssertableTo(iface, asked.under))
	})
	return public + " " + inner
}

// observeCore runs a program and returns the underlying type that the
// types of the type set of its result share, or why there is none.
func observeCore(_ string, program []string) (answer string) {
	defer func() {
		if cause := recover(); cause != nil {
			answer = "panic"
			explain(cause)
		}
	}()
	top, _ := run(program)
	t, ok := top.(types.Type)
	if !ok {
		return skipped
	}
	under, err := commonUnder(t, nil)
	if err != nil {
		return "none " + formatTypeError(err, nil)
	}
	return types.TypeString(under, nil)
}

// observeValid runs a program but for its last word, check:2:1, and
// returns the instance of the type under two type arguments by the
// context 1, as Instantiate makes it when it validates, or what it
// refuses for.
func observeValid(_ string, program []string) (answer string) {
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
	targs := popN[types.Type](m, number(parts[1]))
	inst, err := types.Instantiate(m.ctxts[number(parts[2])], m.typ(), targs, true)
	var argument *types.ArgumentError
	switch {
	case errors.As(err, &argument):
		return fmt.Sprintf("arg=%d %s", argument.Index, argument.Err)
	case err != nil:
		return "refused " + err.Error()
	}
	return "ok " + types.TypeString(inst, nil)
}

const (
	// defined keeps a defined type M over int as 1, S over []int as 2,
	// and W over int with the method M() as 3.
	defined = "tname:1:M basic:2 named keep:1 tname:2:S basic:2 slice named keep:2 " +
		"tname:1:W basic:2 named dup var:1:r sig:0:0:0:1:0:0 func:1:M addmethod keep:3 "
	// emm is the method M() of an interface.
	emm = "sig:0:0:0:0:0:0 func:1:M "
	// hasM is a defined type over int with the method M().
	hasM = "tname:1:T basic:2 named dup var:1:r sig:0:0:0:1:0:0 func:1:M addmethod "
	// wantsM is an interface with the method M().
	wantsM = emm + "iface:1:0"
)

// writtenImplements are programs written by hand that leave a type
// under what it is to implement.
var writtenImplements = []string{
	// What is no interface: a type, a pointer to an interface and a
	// pointer to a type parameter, also under a defined type.
	"basic:2 basic:17", "basic:2 univ:error pointer", "basic:2 univ:any tparam:1:P pointer",
	"basic:2 tname:1:E univ:error pointer named", "univ:error univ:error pointer",
	// The invalid type and a pointer to it implement anything.
	"basic:0 univ:error", "basic:2 basic:0", "basic:0 pointer univ:error", "basic:0 alias:1:A univ:error",
	"basic:0 alias:1:A pointer univ:error", "tname:1:T basic:0 named univ:error",
	"tname:1:T basic:0 named pointer univ:error", "tname:1:T niltype named pointer univ:error",
	"basic:0 iface:0:0", "basic:0 pointer pointer univ:error",
	// No type.
	"niltype univ:error", "basic:2 niltype", "tname:1:T niltype named univ:error",
	// The interface of everything and type sets of nothing.
	"basic:2 univ:any", "basic:2 iface:0:0", "basic:2 basic:17 iface:0:2 univ:error",
	"basic:2 basic:2 basic:17 iface:0:2", "basic:2 basic:17 iface:0:2 basic:2 basic:17 iface:0:2",
	"basic:2 tname:1:None basic:2 basic:17 iface:0:2 named",
	// The interface of everything is not asked what implements it: a
	// type whose type set Go panics for does, and panics elsewhere.
	"univ:any tparam:1:Q iface:0:1 univ:any", "univ:any tparam:1:Q iface:0:1 " + wantsM,
	// Comparable: strictly, and as the specification has it for a
	// constraint.
	"basic:2 univ:comparable", "basic:2 slice univ:comparable", "univ:any univ:comparable",
	"univ:error univ:comparable", "univ:any field:1:x:0 struct:1 univ:comparable",
	"basic:2 slice field:1:x:0 struct:1 univ:comparable", "univ:comparable tparam:1:P univ:comparable",
	"univ:any tparam:1:P univ:comparable", "basic:2 basic:17 union:2:00 tparam:1:P univ:comparable",
	"basic:2 basic:2 slice union:2:00 tparam:1:P univ:comparable", "univ:comparable univ:comparable",
	"univ:any array:2 univ:comparable", "sig:0:0:0:0:0:0 univ:comparable", "basic:25 univ:comparable",
	"tname:1:T basic:2 slice named dup var:1:r sig:0:0:0:1:0:0 func:1:M addmethod " + emm + "univ:comparable iface:1:1",
	hasM + emm + "univ:comparable iface:1:1", "univ:any " + emm + "univ:comparable iface:1:1",
	// Type terms: a type of the set, one that is not, one that a tilde
	// would take, and one that the interface names without having it.
	"basic:2 basic:2 basic:17 union:2:00 iface:0:1", "basic:1 basic:2 basic:17 union:2:10 iface:0:1",
	"tname:1:M basic:2 named basic:2 basic:17 union:2:00 iface:0:1", "tname:1:M basic:2 named basic:2 union:1:1 iface:0:1",
	"tname:1:M basic:2 named basic:17 basic:2 union:2:00 iface:0:1",
	"tname:1:M basic:2 named tname:1:N basic:2 named union:1:0 iface:0:1",
	"tname:1:M basic:2 named dup union:1:0 iface:0:1",
	"basic:2 slice basic:2 slice basic:17 union:2:00 univ:comparable iface:0:2",
	"basic:17 basic:2 basic:17 union:2:00 basic:2 iface:0:2",
	"basic:17 basic:2 basic:17 union:2:00 iface:0:1 basic:2 iface:0:2",
	"basic:17 tname:1:U basic:2 basic:17 union:2:00 iface:0:1 named basic:2 iface:0:2",
	"basic:1 basic:2 iface:0:1", "basic:2 basic:2 iface:0:1 implicit", "basic:1 basic:2 iface:0:1 implicit",
	"basic:1 tname:1:C basic:2 basic:17 union:2:10 iface:0:1 named",
	// A term of a type that is found only under a tilde keeps the
	// first such type.
	"tname:1:M basic:2 named basic:17 basic:2 basic:2 alias:1:A union:3:000 iface:0:1",
	// An interface is in the set when its types are.
	"basic:2 iface:0:1 basic:2 basic:17 union:2:10 iface:0:1", "basic:2 basic:1 union:2:00 iface:0:1 basic:2 union:1:1 iface:0:1",
	"basic:2 basic:17 union:2:00 tparam:1:P basic:2 basic:17 union:2:11 iface:0:1",
	"basic:2 basic:17 union:2:00 tparam:1:P basic:2 union:1:1 iface:0:1",
	"univ:any tparam:1:P basic:2 union:1:1 iface:0:1", "univ:any basic:2 union:1:1 iface:0:1",
	"univ:error basic:2 union:1:1 iface:0:1", "univ:comparable basic:2 union:1:1 iface:0:1",
	"basic:2 slice iface:0:1 basic:2 slice basic:17 union:2:00 iface:0:1",
	// A type parameter is what is implemented.
	"basic:2 basic:2 union:1:1 tparam:1:P", "basic:17 basic:2 union:1:1 tparam:1:P", "basic:2 univ:any tparam:1:P",
	"basic:2 slice univ:comparable tparam:1:P", "univ:any tparam:1:P dup", "basic:2 niltype tparam:1:P",
	"niltype tparam:1:P univ:error",
	// Methods and terms together: the method is said first.
	hasM + emm + "basic:2 union:1:1 iface:1:1",
	"tname:1:T basic:17 named dup var:1:r sig:0:0:0:1:0:0 func:1:M addmethod " + emm + "basic:2 union:1:1 iface:1:1",
	"basic:2 " + emm + "basic:2 union:1:1 iface:1:1", hasM + wantsM, hasM + "pointer " + wantsM,
	"basic:2 " + wantsM, "basic:2 pointer " + wantsM, "univ:error pointer " + wantsM,
	"univ:any tparam:1:P pointer " + wantsM, "basic:2 univ:error", "univ:error univ:error", "univ:any univ:error",
	wantsM + " " + wantsM, wantsM + " tparam:1:P " + wantsM, "basic:2 param:1:x sig:1:0:0:0:0:0 func:1:M iface:1:0 " + wantsM,
	// A method of another type: its text, with the names of the
	// parameters left out, then with the package of the first field
	// that is not exported, and without a text when that is the same.
	hasM + "basic:2 param:1:x sig:1:0:0:0:0:0 func:1:M iface:1:0",
	hasM + "basic:2 param:1:x basic:17 param:1: sig:1:1:0:0:0:0 func:1:M iface:1:0",
	"tname:1:T basic:2 named dup var:1:r basic:17 slice param:1:rest sig:1:0:1:1:0:0 func:1:M addmethod " +
		"basic:17 slice param:1:all sig:1:0:0:0:0:0 func:1:M iface:1:0",
	"tname:1:T basic:2 named dup var:1:r basic:2 field:1:x:0 struct:1 param:1:p sig:1:0:0:1:0:0 func:1:M addmethod " +
		"basic:2 field:2:x:0 struct:1 param:1:p sig:1:0:0:0:0:0 func:1:M iface:1:0",
	"tname:1:T basic:2 named dup var:1:r basic:2 field:1:X:0 basic:2 field:1:int:1 struct:2:a:b param:1:p sig:1:0:0:1:0:0 " +
		"func:1:M addmethod basic:2 field:1:X:0 basic:2 field:2:int:1 struct:2:a:b param:1:p sig:1:0:0:0:0:0 func:1:M iface:1:0",
	"tname:1:T basic:2 named dup var:1:r basic:2 field:1:y:0 struct:1 field:1:x:0 struct:1 param:1:p sig:1:0:0:1:0:0 " +
		"func:1:M addmethod basic:2 field:2:y:0 struct:1 field:2:x:0 struct:1 param:1:p sig:1:0:0:0:0:0 func:1:M iface:1:0",
	"tname:1:T basic:2 named dup var:1:r basic:2 field:1:y:0 struct:1 field:1:X:0 struct:1 param:1:p sig:1:0:0:1:0:0 " +
		"func:1:M addmethod basic:2 field:2:y:0 struct:1 field:1:X:0 struct:1 param:1:p sig:1:0:0:0:0:0 func:1:M iface:1:0",
	"tname:1:T basic:2 named dup var:1:r basic:2 field:0:x:0 struct:1 param:1:p sig:1:0:0:1:0:0 func:1:M addmethod " +
		"basic:2 field:2:x:0 struct:1 param:1:p sig:1:0:0:0:0:0 func:1:M iface:1:0",
	"tname:1:T basic:2 named dup var:1:r univ:any tparam:1:P param:1:p sig:1:0:0:1:0:0 func:1:M addmethod " +
		"univ:any tparam:1:P param:1:p sig:1:0:0:0:0:0 func:1:M iface:1:0",
	"tname:1:T basic:2 named dup var:1:r tname:1:N basic:2 named param:1:p sig:1:0:0:1:0:0 func:1:M addmethod " +
		"tname:2:N basic:2 named param:1:p sig:1:0:0:0:0:0 func:1:M iface:1:0",
	// A method under a name of another case, with its text.
	"tname:1:T basic:2 named dup var:1:r basic:2 param:1:x sig:1:0:0:1:0:0 func:1:m addmethod " + wantsM,
	// A struct that embeds the invalid type may have any method: by
	// itself, behind a pointer, under a defined type, and further in.
	"basic:0 field:1:E:1 struct:1 " + wantsM, "basic:0 field:1:E:1 struct:1 pointer " + wantsM,
	"basic:0 field:1:e:0 struct:1 " + wantsM, "basic:0 field:1:E:1 struct:1 field:1:In:1 struct:1 " + wantsM,
	"basic:0 field:1:E:1 struct:1 field:1:in:0 struct:1 " + wantsM,
	"tname:1:T basic:0 field:1:E:1 struct:1 named " + wantsM,
	"tname:1:T basic:0 field:1:E:1 struct:1 named pointer " + wantsM,
	"basic:0 field:1:E:1 struct:1 pointer pointer " + wantsM,
	"basic:0 field:1:E:1 struct:1 pointer field:1:P:1 struct:1 " + wantsM,
	"basic:2 field:1:A:1 basic:0 field:1:E:1 struct:2 " + wantsM,
	"basic:0 alias:1:A field:1:E:1 struct:1 " + wantsM,
	"tname:1:T niltype named dup pointer field:1:P:1 struct:1 setunder " + wantsM,
	"tname:1:T niltype named dup pointer field:1:P:1 basic:0 field:1:E:1 struct:2 setunder " + wantsM,
	"niltype field:1:E:1 struct:1 " + wantsM, "basic:0 field:1:E:1 struct:1 " + emm + "basic:2 union:1:1 iface:1:1",
	// What can be asserted: an interface always, another type when it
	// has the methods.
	hasM + "iface:0:0", "basic:2 " + wantsM + " tname:1:I swap named", hasM + "basic:17",
}

// writtenCores are programs written by hand that leave a type to ask
// for the underlying type its type set shares.
var writtenCores = []string{
	"basic:2", "tname:1:M basic:2 named", "tname:1:T niltype named", "univ:error", "basic:2 alias:1:A", "basic:0",
	"univ:any tparam:1:P", "univ:comparable tparam:1:P", "basic:2 basic:17 iface:0:2 tparam:1:P",
	"basic:2 basic:17 union:2:00 tparam:1:P", "basic:2 tname:1:M basic:2 named union:2:10 tparam:1:P",
	"tname:1:M basic:2 named basic:2 union:2:01 tparam:1:P", "basic:2 union:1:1 tparam:1:P alias:1:A",
	"basic:2 slice tname:1:S basic:2 slice named union:2:00 tparam:1:P", "niltype tparam:1:P",
	"tname:1:T niltype named union:1:0 tparam:1:P", "basic:2 tname:1:T niltype named union:2:00 tparam:1:P",
	// Channels: the one that can do least is the answer, and two that
	// can do different things have none.
	"basic:2 chan:0 basic:2 chan:2 union:2:00 tparam:1:P", "basic:2 chan:2 basic:2 chan:0 union:2:00 tparam:1:P",
	"basic:2 chan:1 basic:2 chan:2 union:2:00 tparam:1:P", "basic:2 chan:0 basic:17 chan:0 union:2:00 tparam:1:P",
	"basic:2 chan:0 basic:2 union:2:00 tparam:1:P", "basic:2 basic:2 chan:0 union:2:00 tparam:1:P",
	"basic:2 chan:2 basic:2 chan:0 basic:2 chan:1 union:3:000 tparam:1:P",
	"basic:2 chan:0 basic:2 chan:1 basic:2 chan:2 union:3:000 tparam:1:P",
	"basic:2 chan:1 basic:2 chan:1 union:2:10 tparam:1:P", "basic:2 chan:0 basic:2 chan:0 union:2:10 tparam:1:P",
	"tname:1:C basic:2 chan:0 named basic:2 chan:2 union:2:00 tparam:1:P",
	"tname:1:C basic:2 chan:1 named tname:1:D basic:2 chan:2 named union:2:00 tparam:1:P",
	"tname:1:C basic:2 chan:0 named tname:1:D basic:17 chan:2 named union:2:00 tparam:1:P",
	"basic:2 chan:0 basic:2 alias:1:A chan:2 union:2:00 tparam:1:P",
	// Two channel types that can do the same.
	"tname:1:C basic:2 chan:1 named basic:2 chan:1 union:2:00 tparam:1:P",
	"basic:2 chan:2 tname:1:C basic:2 chan:2 named union:2:00 tparam:1:P",
	// A tilde before a type that is not its own underlying type takes
	// no type.
	"tname:1:N basic:2 named union:1:1 tparam:1:P", "tname:1:N basic:2 named basic:2 union:2:10 tparam:1:P",
}

const (
	// oneParam makes a generic type G with one type parameter, whose
	// constraint is on top, and leaves it over int.
	oneParam = "tparam:1:P keep:5 tname:1:G niltype named load:5 settparams:1 basic:2 setunder "
	// elems makes G[E any, S ~[]E] over int.
	elems = "univ:any tparam:1:E keep:5 load:5 slice union:1:1 iface:0:1 implicit tparam:1:S keep:6 " +
		"tname:1:G niltype named load:5 load:6 settparams:2 basic:2 setunder "
	// selfish makes G[P interface{ M(P) }] over int.
	selfish = "niltype tparam:1:P keep:5 load:5 load:5 param:1:x sig:1:0:0:0:0:0 func:1:M iface:1:0 setconstraint " +
		"tname:1:G niltype named load:5 settparams:1 basic:2 setunder "
)

// writtenValid are programs written by hand that end in an
// instantiation which is validated.
var writtenValid = []string{
	"univ:any " + oneParam + "basic:2 check:1:1", "univ:any " + oneParam + "basic:2 basic:17 check:2:1",
	"univ:any " + oneParam + "check:0:1", "tname:1:T basic:2 named basic:2 check:1:1", "basic:2 basic:2 check:1:1",
	"univ:any " + oneParam + "niltype check:1:1", "univ:any " + oneParam + "basic:2 check:1:0",
	"basic:2 alias:1:A basic:2 check:1:1", "sig:0:0:0:0:0:0 basic:2 check:1:1",
	// A constraint that is not met: by the first argument and by the
	// second.
	"basic:2 union:1:1 iface:0:1 " + oneParam + "basic:17 check:1:1",
	"basic:2 union:1:1 iface:0:1 " + oneParam + "tname:1:M basic:2 named check:1:1",
	"univ:comparable " + oneParam + "basic:2 slice check:1:1", "univ:comparable " + oneParam + "univ:any check:1:1",
	wantsM + " " + oneParam + "basic:2 check:1:1", wantsM + " " + oneParam + hasM + "check:1:1",
	// A constraint over another type parameter is read with the type
	// arguments in place.
	elems + "basic:2 basic:2 slice check:2:1", elems + "basic:2 basic:17 slice check:2:1",
	elems + "basic:2 slice basic:2 check:2:1", elems + "basic:2 tname:1:L basic:2 slice named check:2:1",
	elems + "basic:2 check:1:1", elems + "basic:0 basic:2 check:2:1",
	// A constraint with a method over the type parameter itself.
	selfish + "tname:1:T basic:2 named dup var:1:r pick:1 param:1:x sig:1:0:0:1:0:0 func:1:M addmethod check:1:1",
	selfish + "tname:1:T basic:2 named dup var:1:r basic:2 param:1:x sig:1:0:0:1:0:0 func:1:M addmethod check:1:1",
	selfish + "basic:2 check:1:1",
	// A function type and an alias with type parameters.
	"basic:2 union:1:1 iface:0:1 tparam:1:P dup param:1:x sig:1:0:0:0:0:1 basic:2 check:1:1",
	"basic:2 union:1:1 iface:0:1 tparam:1:P dup param:1:x sig:1:0:0:0:0:1 basic:17 check:1:1",
	"basic:2 union:1:1 iface:0:1 tparam:1:P dup param:1:x sig:1:0:0:0:0:1 basic:2 basic:2 check:2:1",
	"basic:2 union:1:1 iface:0:1 tparam:1:P keep:5 load:5 slice alias:1:A load:5 settparams:1 basic:2 check:1:1",
	"basic:2 union:1:1 iface:0:1 tparam:1:P keep:5 load:5 slice alias:1:A load:5 settparams:1 basic:17 check:1:1",
	// A context gives the instance it has.
	"univ:any " + oneParam + "dup basic:2 inst:1:1 swap basic:2 check:1:1",
	// A constraint that is an instance of a generic interface.
	"tname:1:I niltype named keep:1 univ:any tparam:1:Q keep:2 load:1 load:2 settparams:1 " +
		"load:2 param:1: sig:0:1:0:0:0:0 func:1:Get iface:1:0 setunder basic:2 inst:1:0 " + oneParam + "basic:2 check:1:1",
	// A type argument whose type set Go panics for.
	wantsM + " " + oneParam + "univ:any tparam:1:Q iface:0:1 check:1:1",
}

// boundLeaves are the types that the terms of a random constraint and
// the types that are to satisfy it are made of.
var boundLeaves = []string{"basic:2", "basic:2", "basic:17", "basic:1", "basic:8", "univ:byte", "load:1", "load:1", "load:2",
	"load:3", "basic:2 slice", "basic:2 alias:1:A", "univ:any field:1:x:0 struct:1", "basic:2 chan:0", "basic:2 chan:1",
	"basic:2 chan:2", "basic:17 chan:0", "basic:14", "sig:0:0:0:0:0:0", "basic:2 pointer", "load:3 pointer"}

// A bounds makes random constraints and types to hold against them.
type bounds struct{ random *rand.Rand }

func (b bounds) leaf() []string {
	return strings.Fields(boundLeaves[b.random.IntN(len(boundLeaves))])
}

// constraint makes an interface of terms, comparable and the method
// M(), which is sometimes the constraint of a type parameter, a defined
// type or behind a pointer.
func (b bounds) constraint(depth int) []string {
	var program []string
	methods, embeddeds := 0, b.random.IntN(3)
	if b.random.IntN(4) == 0 {
		program = append(program, strings.Fields(emm)...)
		methods = 1
	}
	for range embeddeds {
		switch kind := b.random.IntN(8); {
		case kind == 0:
			program = append(program, "univ:comparable")
		case kind == 1:
			program = append(program, strings.Fields([]string{"univ:any", "univ:error", wantsM}[b.random.IntN(3)])...)
		case kind == 2 && depth > 0:
			program = append(program, b.constraint(depth-1)...)
		default:
			count := 1 + b.random.IntN(3)
			tildes := ""
			for range count {
				program = append(program, b.leaf()...)
				tildes += fmt.Sprint(b.random.IntN(2))
			}
			program = append(program, fmt.Sprintf("union:%d:%s", count, tildes))
		}
	}
	program = append(program, fmt.Sprintf("iface:%d:%d", methods, embeddeds))
	switch b.random.IntN(12) {
	case 0, 1:
		program = append(program, "tparam:1:P")
	case 2:
		program = append(program, "tname:1:C", "swap", "named")
	case 3:
		program = append(program, "pointer")
	}
	return program
}

// candidate makes a type to hold against a constraint.
func (b bounds) candidate() []string {
	switch b.random.IntN(12) {
	case 0:
		return []string{[]string{"univ:any", "univ:error", "univ:comparable"}[b.random.IntN(3)]}
	case 1, 2:
		return b.constraint(1)
	case 3:
		return append(b.leaf(), "field:1:E:1", "basic:0", "field:1:F:"+fmt.Sprint(b.random.IntN(2)), "struct:2")
	case 4:
		return append(b.leaf(), "pointer")
	}
	return b.leaf()
}

// generic makes a generic type with one or two type parameters, the
// second sometimes over the first, and type arguments for it, and ends
// in the instantiation that is validated.
func (b bounds) generic() []string {
	program := strings.Fields(defined)
	count := 1 + b.random.IntN(2)
	program = append(program, b.constraint(1)...)
	program = append(program, "tparam:1:P", "keep:5")
	if count == 2 {
		switch b.random.IntN(3) {
		case 0:
			program = append(program, "load:5", []string{"slice", "pointer", "chan:0"}[b.random.IntN(3)],
				fmt.Sprint("union:1:", b.random.IntN(2)), "iface:0:1")
		case 1:
			program = append(program, "load:5", "param:1:", "sig:0:1:0:0:0:0", "func:1:Get", "iface:1:0")
		default:
			program = append(program, b.constraint(1)...)
		}
		program = append(program, "tparam:1:Q", "keep:6")
	}
	switch b.random.IntN(6) {
	case 0:
		// A function type.
		program = append(program, "load:5", "param:1:x", fmt.Sprintf("sig:1:0:0:0:0:%d", count))
	case 1:
		// An alias.
		program = append(program, "load:5", "slice", "alias:1:A", "load:5")
		if count == 2 {
			program = append(program, "load:6")
		}
		program = append(program, fmt.Sprint("settparams:", count))
	default:
		program = append(program, "tname:1:G", "niltype", "named", "load:5")
		if count == 2 {
			program = append(program, "load:6")
		}
		program = append(program, fmt.Sprint("settparams:", count), "load:5", "field:1:f:0", "struct:1", "setunder")
	}
	given := count
	if b.random.IntN(16) == 0 {
		given += b.random.IntN(3) - 1
	}
	first := b.candidate()
	program = append(program, first...)
	if given == 2 {
		switch b.random.IntN(3) {
		case 0:
			// What the second constraint may ask of the first argument.
			program = append(program, first...)
			program = append(program, []string{"slice", "pointer", "chan:0"}[b.random.IntN(3)])
		default:
			program = append(program, b.candidate()...)
		}
	}
	for range given - 2 {
		program = append(program, b.candidate()...)
	}
	return append(program, fmt.Sprintf("check:%d:%d", given, b.random.IntN(2)))
}

// implementing records whether the type under the top of a program
// implements and satisfies the one on top and can be asserted to.
func (r *recorder) implementing(program []string) {
	r.record("impl", program, observeImpl)
	r.record("sat", program, observeImpl)
	r.record("assert", program, observeAssert)
}

// validated records the last instantiation of a program of instances
// once more, validated, where the program ends in it.
func (r *recorder) validated(program []string) {
	last := len(program) - 1
	if count, found := strings.CutPrefix(program[last], "inst:"); found {
		checked := append(append([]string{}, program[:last]...), "check:"+count)
		r.record("valid", checked, observeValid)
	}
}

// bounded records a random pair of a type and a constraint, the
// underlying type that each has, and a random instantiation that is
// validated.
func (r *recorder) bounded() {
	b := bounds{r.bounds}
	candidate := append(strings.Fields(defined), b.candidate()...)
	constraint := b.constraint(1)
	r.implementing(append(append([]string{}, candidate...), constraint...))
	r.record("core", candidate, observeCore)
	r.record("core", append(strings.Fields(defined), constraint...), observeCore)
	r.record("valid", b.generic(), observeValid)
}

// fixedImplements records the programs of the implements part that
// every recording has.
func (r *recorder) fixedImplements() {
	for _, list := range [][]string{writtenImplements, writtenMissing, writtenWanting} {
		for _, program := range list {
			r.implementing(strings.Fields(program))
		}
	}
	for _, program := range fixedPairs() {
		r.implementing(program)
	}
	for _, program := range writtenCores {
		r.record("core", strings.Fields(program), observeCore)
	}
	for _, program := range fixedSets() {
		r.record("core", program, observeCore)
	}
	for _, program := range writtenValid {
		r.record("valid", strings.Fields(program), observeValid)
	}
}
