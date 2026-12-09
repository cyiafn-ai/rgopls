package main

import (
	"fmt"
	"go/ast"
	"go/constant"
	"go/token"
	"go/types"
	"reflect"
	"runtime/debug"
	"strings"
	"unsafe"
)

//go:linkname infer go/types.(*Checker).infer
func infer(check *types.Checker, posn positioner, tparams []*types.TypeParam, targs []types.Type, params *types.Tuple,
	args []*operand, reverse bool, err *failure) []types.Type

// A positioner is the positioner of go/types.
type positioner interface{ Pos() token.Pos }

// nowhere is the position of the call that is inferred for.
type nowhere struct{}

func (nowhere) Pos() token.Pos { return token.NoPos }

// An operand is the operand of go/types, field by field.
type operand struct {
	mode byte
	expr ast.Expr
	typ  types.Type
	val  constant.Value
	id   int
}

// A failure is the error_ of go/types, field by field.
type failure struct {
	check *types.Checker
	desc  []described
	code  int
	soft  bool
}

type described struct {
	posn positioner
	msg  string
}

// The modes of an operand that inference tells apart: an invalid one,
// a value, which an untyped nil is, and a constant for any other.
const (
	modeInvalid  = 0
	modeConstant = 4
	modeValue    = 7
)

// before sets the language version of a checker that checks no file,
// which is none, to Go 1.20: inference does not look at the methods
// of interfaces then.
func before(check *types.Checker) {
	version := reflect.ValueOf(check).Elem().FieldByName("version")
	*(*string)(unsafe.Pointer(version.UnsafeAddr())) = "go1.20"
}

// observeInfer runs a program but for its last word, fer:2:1:1:0:74,
// and returns the type arguments that the checker infers. The word
// takes the type of a parameter and the type of its argument for each
// digit after its last colon, which is the mode of the argument (0 is
// invalid, 7 a value, 4 a constant), one type argument below them and
// two type parameters below that. The third number says whether
// interfaces are inferred from and the fourth whether the error is
// worded for a call the other way round. The answer is ok and the
// types, none where Go infers nothing and says nothing, or err and
// what it says. An argument whose type is another one afterwards
// follows with that.
//
// Go sets the default types of untyped arguments in the order of a
// map. Where two of them are of different kinds, the answer is taken
// only if it is the same many times over.
func observeInfer(_ string, program []string) string {
	answer, untyped := inferOnce(program)
	for again := 0; untyped && again < 23; again++ {
		if other, _ := inferOnce(program); other != answer {
			return skipped
		}
	}
	return answer
}

// inferOnce is one answer of observeInfer, and whether untyped
// arguments of two kinds are among the arguments.
func inferOnce(program []string) (answer string, untyped bool) {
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
	modes := parts[5]
	args := make([]*operand, len(modes))
	params := make([]*types.Var, len(modes))
	kinds := map[types.Type]bool{}
	for i := len(modes) - 1; i >= 0; i-- {
		arg := m.typ()
		args[i] = &operand{mode: modes[i] - '0', expr: ast.NewIdent(fmt.Sprint("a", i)), typ: arg}
		params[i] = types.NewParam(token.NoPos, nil, "", m.typ())
		if basic, ok := arg.(*types.Basic); ok && basic.Info()&types.IsUntyped != 0 {
			kinds[arg] = true
		}
	}
	targs := make([]types.Type, number(parts[2]))
	for i := len(targs) - 1; i >= 0; i-- {
		targs[i] = m.typ()
	}
	tparams := popN[*types.TypeParam](m, number(parts[1]))
	check := types.NewChecker(&types.Config{}, token.NewFileSet(), m.pkgs[1], nil)
	if parts[3] == "0" {
		before(check)
	}
	relative := func(pkg *types.Package) string {
		if pkg == m.pkgs[1] {
			return ""
		}
		return pkg.Name()
	}
	were := make([]string, len(args))
	for i, arg := range args {
		were[i] = types.TypeString(arg.typ, relative)
	}
	said := &failure{check: check}
	var tuple *types.Tuple
	if len(params) > 0 {
		tuple = types.NewTuple(params...)
	}
	inferred := infer(check, nowhere{}, tparams, targs, tuple, args, parts[4] == "1", said)
	var out strings.Builder
	switch {
	case len(said.desc) > 0:
		out.WriteString("err " + said.desc[0].msg)
	case inferred == nil:
		out.WriteString("none")
	default:
		out.WriteString("ok")
		for _, typ := range inferred {
			out.WriteString(" " + types.TypeString(typ, relative))
		}
	}
	for i, arg := range args {
		if now := types.TypeString(arg.typ, relative); now != were[i] {
			fmt.Fprintf(&out, " !%d=%s", i, now)
		}
	}
	return out.String(), len(kinds) > 1
}

// bound is the words that give the type parameter kept under a number
// the constraint that words make.
func bound(kept int, words string) string {
	return fmt.Sprintf("load:%d %s setconstraint", kept, words)
}

// only is the constraint of one term: the type that words make, and
// with a tilde every type whose underlying type it is.
func only(words string, tilde bool) string {
	if tilde {
		return words + " union:1:1 iface:0:1"
	}
	return words + " union:1:0 iface:0:1"
}

// inf is a program of inference: setup runs first, last is what
// follows fer: in its last word, and types are the type arguments
// and then the type of each parameter and of its argument. The type
// parameters are P, Q and R, as many as last asks for.
func inf(setup, last string, types ...string) []string {
	return programAfter("fer:", setup, last, types...)
}

const (
	untypedInt   = "basic:20"
	untypedFloat = "basic:22"
	untypedText  = "basic:24"
	untypedNil   = "basic:25"
	// getP and getQ are the methods Get() P and Get() Q, and getsQ is
	// interface{ Get() Q }.
	getP  = intP + " param:1: sig:0:1:0:0:0:0 func:1:Get"
	getQ  = intQ + " param:1: sig:0:1:0:0:0:0 func:1:Get"
	getsQ = getQ + " iface:1:0"
	// genericQ is func[Q any](Q) Q, and plainP is func(P) P.
	genericQ = intQ + " " + intQ + " param:1: " + intQ + " param:1: sig:1:1:0:0:0:1"
	plainP   = intP + " param:1: " + intP + " param:1: sig:1:1:0:0:0:0"
	// typeless is a struct whose field has no type.
	typeless = "niltype field:1:f:0 struct:1"
)

// writtenInfer are the programs of inference written by hand.
func writtenInfer() [][]string {
	sliceOfQ := bound(10, only(intQ+" slice", true))
	return [][]string{
		// A type parameter takes the type of its argument.
		inf("", "1:0:1:0:7", intP, "basic:2"), inf("", "1:0:1:0:5", intP, "load:1"),
		inf("", "1:0:1:0:7", intP+" slice", "basic:2 slice"), inf("", "1:0:1:0:7", intP+" slice", "load:2"),
		inf("", "1:0:1:0:7", "load:6 "+intP+" inst:1:0", "load:6 basic:2 inst:1:0"),
		inf("", "2:0:1:0:77", intP, "basic:2", intQ, "basic:17"),
		inf("", "2:0:1:0:7", intP+" "+intQ+" map", "basic:17 basic:2 map"),
		inf("", "1:0:1:0:77", intP, "basic:2", intP, "basic:2"),
		inf("", "1:0:1:0:7", intP+" chan:0", "basic:2 chan:2"),
		// An argument that does not fit: nothing is known yet, the
		// parameter is as it was, or it is written with what is known,
		// and the other way round.
		inf("", "1:0:1:0:7", intP+" slice", "basic:2"), inf("", "1:0:1:1:7", intP+" slice", "basic:2"),
		inf("", "2:0:1:0:7", intP+" "+intQ+" map", "basic:2"),
		inf("", "3:0:1:0:7", intP+" "+intQ+" map "+intR+" map", "basic:2"),
		inf("", "1:0:1:0:77", intP, "basic:2", intP, "basic:17"), inf("", "1:0:1:1:77", intP, "basic:2", intP, "basic:17"),
		inf("", "2:0:1:0:77", intP+" slice", "basic:2 slice", intQ+" slice", "basic:17"),
		inf("", "2:0:1:0:77", intQ+" slice", "basic:2 slice", intP+" slice", "basic:17"),
		inf("", "2:0:1:1:77", intQ+" slice", "basic:2 slice", intP+" slice", "basic:17"),
		inf("", "2:0:1:0:77", intP+" slice", "basic:2 slice", intP+" "+intQ+" map", "basic:17"),
		inf("", "2:0:1:1:77", intP+" slice", "basic:2 slice", intP+" "+intQ+" map", "basic:17"),
		inf("", "2:0:1:0:77", intQ+" slice", "basic:2 slice", intP+" "+intQ+" map", "basic:17"),
		inf("", "1:0:1:0:7", intP+" slice", "load:1"), inf("", "1:0:1:0:7", intP+" slice", "tname:2:T basic:2 named"),
		// A type parameter that no argument says anything about.
		inf("", "2:0:1:0:7", intP, "basic:2"), inf("", "2:0:1:0:7", intQ, "basic:2"), inf("", "1:0:1:0:"),
		inf("", "1:0:1:0:7", "basic:2", "basic:17"), inf("", "1:0:1:0:7", "basic:2", "basic:2"),
		inf("", "3:0:1:0:77", intP, "basic:2", intR, "basic:2"),
		// Type arguments that are given: all of them, the first, and
		// one that is none. A parameter is written with them first,
		// and is not looked at when nothing is left to infer in it.
		inf("", "1:1:1:0:7", "basic:2", intP, "basic:17"), inf("", "1:1:1:0:", "basic:2"),
		inf("", "2:1:1:0:77", "basic:2", intP, "basic:17", intQ, "basic:17"),
		inf("", "2:1:1:0:7", "basic:2", intP, "basic:17"), inf("", "2:2:1:0:7", "niltype", "basic:2", intP, "basic:17"),
		inf("", "2:2:1:0:7", "basic:2", "niltype", intQ, "basic:17"), inf("", "2:2:1:0:", "basic:2", "basic:17"),
		inf("", "2:1:1:0:7", "basic:2", intP+" "+intQ+" map", "basic:2 basic:17 map"),
		inf("", "2:1:1:0:7", "basic:2", intP+" "+intQ+" map", "basic:17 basic:17 map"),
		inf("", "2:1:1:0:7", "niltype", intP+" "+intQ+" map", "basic:17 basic:17 map"),
		inf("", "2:2:1:0:7", "basic:2", "basic:2", intP, "basic:17 slice"), inf("", "1:1:1:0:0", "basic:2", intP, "basic:17"),
		// Untyped arguments: the largest kind and its default type,
		// two kinds that do not go together, a typed argument that
		// decides, a parameter that is more than a type parameter,
		// and nil.
		inf("", "1:0:1:0:4", intP, untypedInt), inf("", "1:0:1:0:44", intP, untypedInt, intP, untypedFloat),
		inf("", "1:0:1:0:44", intP, untypedFloat, intP, untypedInt), inf("", "1:0:1:0:44", intP, untypedInt, intP, untypedText),
		inf("", "1:0:1:0:444", intP, untypedInt, intP, "basic:21", intP, "basic:23"),
		inf("", "1:0:1:0:47", intP, untypedInt, intP, "basic:17"), inf("", "1:0:1:0:74", intP, "basic:17", intP, untypedInt),
		inf("", "1:0:1:0:4", intP+" slice", untypedInt), inf("", "1:0:1:0:7", intP, untypedNil),
		inf("", "1:0:1:0:4", intP, untypedNil), inf("", "1:0:1:0:74", intP, untypedNil, intP, untypedInt),
		inf("", "1:0:1:0:4", intP+" alias:1:A", untypedInt), inf("", "2:0:1:0:44", intP, untypedInt, intQ, untypedText),
		inf("", "1:0:1:0:4", intP, "basic:19"), inf("", "1:0:1:0:7", intP, untypedInt), inf("", "1:0:1:0:5", intP, untypedFloat),
		inf("", "1:0:1:0:4", "basic:2", untypedInt), inf("", "1:1:1:0:4", "niltype", intP, untypedInt),
		inf("", "2:1:1:0:44", "basic:17", intP, untypedInt, intQ, untypedInt),
		// An invalid argument: nothing is inferred and nothing said.
		inf("", "1:0:1:0:0", intP, "basic:2"), inf("", "1:0:1:0:70", intP, "basic:2", intP, "basic:17"),
		inf("", "1:0:1:0:07", intP+" slice", "basic:2", intP, "basic:17"), inf("", "1:0:1:0:0", intP, "basic:0"),
		// What Go asserts: a type parameter, no more type arguments
		// than type parameters.
		inf("", "0:0:1:0:"), inf("", "0:0:1:0:7", "basic:2", "basic:2"), inf("", "1:2:1:0:", "basic:2", "basic:17"),
		// The underlying type that the type set of a constraint
		// shares: it is unified with what is known, and where there
		// is one term without a tilde it is the type.
		inf(sliceOfQ, "2:0:1:0:7", intP, "basic:2 slice"), inf(sliceOfQ, "2:0:1:0:7", intP, "load:2"),
		inf(sliceOfQ, "2:0:1:0:7", intP, "basic:2"), inf(sliceOfQ, "2:0:1:0:7", intQ, "basic:2"),
		inf(sliceOfQ, "2:2:1:0:", "niltype", "basic:2"), inf(sliceOfQ, "2:1:1:0:", "basic:2 slice"),
		inf(sliceOfQ, "2:1:1:0:", "basic:2"), inf(sliceOfQ, "2:0:1:0:77", intP, "basic:2 slice", intQ, "basic:17"),
		inf(bound(10, only(intQ+" slice", false)), "2:2:1:0:", "niltype", "basic:2"),
		inf(bound(10, only(intQ+" slice", false)), "2:0:1:0:7", intQ, "basic:2"),
		inf(bound(10, only(intQ+" slice", false)), "2:0:1:0:", ""), inf(bound(10, only(intQ+" pointer", false)), "2:0:1:0:7", intQ, "load:1"),
		inf(bound(10, only(intQ+" slice", false)), "2:0:1:0:7", intP, "load:2"),
		inf(bound(10, only("basic:2", false)), "1:0:1:0:"), inf(bound(10, only("basic:2", true)), "1:0:1:0:"),
		inf(bound(10, "basic:2"), "1:0:1:0:"), inf(bound(10, only("basic:2", false)), "1:0:1:0:7", intP, "basic:17"),
		inf(bound(10, only("basic:2", true)), "1:0:1:0:7", intP, "load:1"), inf(bound(10, only("basic:2", true)), "1:0:1:0:7", intP, "basic:17"),
		inf(bound(10, intQ+" slice "+intQ+" slice union:2:11 iface:0:1"), "2:0:1:0:7", intP, "basic:2 slice"),
		inf(bound(10, intQ+" slice "+intQ+" slice union:2:00 iface:0:1"), "2:0:1:0:7", intQ, "basic:2"),
		inf(bound(10, intQ+" slice basic:2 union:2:11 iface:0:1"), "2:0:1:0:7", intP, "basic:2 slice"),
		inf(bound(10, intQ+" chan:0 "+intQ+" chan:2 union:2:11 iface:0:1"), "2:0:1:0:7", intP, "basic:2 chan:2"),
		inf(bound(10, "basic:2 basic:17 union:2:11 iface:0:1"), "1:0:1:0:7", intP, "basic:2"),
		inf(bound(10, only(intQ+" slice", true))+" "+bound(11, only(intR+" slice", true)), "3:0:1:0:7", intP, "basic:2 slice slice"),
		inf(bound(11, only(intP+" slice", false))+" "+bound(12, only(intQ+" slice", false)), "3:0:1:0:7", intP, "basic:2"),
		inf(bound(12, only(intQ+" slice", false))+" "+bound(11, only(intP+" slice", false)), "3:0:1:0:7", intP, "basic:2"),
		inf(bound(10, only(funcOf(intQ, intR), true)), "3:0:1:0:7", intP,
			"basic:2 param:1:a basic:17 param:1: sig:1:1:0:0:0:0"),
		// The methods of a constraint: the type has them, with types
		// that say what other type parameters stand for.
		inf(bound(10, "load:4"), "1:0:1:0:7", intP, "load:3"), inf(bound(10, "load:4"), "1:0:1:0:7", intP, "basic:2"),
		inf(bound(10, "load:4"), "1:0:1:0:7", intP, "load:16"), inf(bound(10, "load:4"), "1:0:1:0:7", intP, "univ:any"),
		inf(bound(10, "load:4"), "1:0:1:0:7", intP, "load:21"), inf(bound(10, "load:4"), "1:0:1:0:7", intP, "load:21 pointer"),
		inf(bound(10, "load:4"), "1:0:1:0:7", intP, "basic:0"), inf(bound(10, "load:4"), "1:0:0:0:7", intP, "basic:2"),
		inf(bound(10, "load:4"), "1:0:1:0:7", intP, "basic:0 field:1:E:1 struct:1"),
		inf(bound(10, "load:4"), "1:0:1:0:7", intP, "basic:2 field:1:M:0 struct:1"),
		inf(bound(10, "load:4"), "1:1:1:0:", "basic:2"), inf(bound(10, "load:4"), "1:0:1:0:"),
		inf(bound(10, getsQ), "2:0:1:0:7", intP, "load:20"), inf(bound(10, getsQ), "2:0:1:0:7", intP, "load:3"),
		inf(bound(10, getsQ), "2:0:1:0:77", intP, "load:20", intQ, "basic:17"),
		inf(bound(10, getsQ), "2:0:1:0:77", intP, "load:20", intQ, "basic:2"),
		inf(bound(10, getsQ), "2:0:0:0:7", intP, "load:20"), inf(bound(10, getsQ), "2:0:1:0:7", intP, "basic:2 "+getsInt),
		inf(bound(10, getsQ), "2:0:1:0:7", intP, "load:19 basic:17 inst:1:0"),
		inf(bound(10, getsQ), "2:0:1:0:7", intQ, "basic:2"),
		inf(bound(10, emm+intQ+" slice union:1:1 iface:1:1"), "2:0:1:0:7", intP, "load:2"),
		inf(bound(10, emm+intQ+" slice union:1:1 iface:1:1"), "2:0:1:0:7", intP,
			"tname:1:T basic:17 slice named dup var:1:r sig:0:0:0:1:0:0 func:1:M addmethod"),
		inf(bound(10, "univ:comparable"), "1:0:1:0:7", intP, "basic:2 slice"),
		// A constraint that is a type parameter, and one that is no
		// type.
		inf(bound(10, intQ), "2:0:1:0:7", intP, "basic:2"), inf("load:10 niltype setconstraint", "1:0:1:0:7", intP, "basic:2"),
		// Types that are inside themselves by what was inferred are
		// not inferred.
		inf(bound(10, only(intP+" slice", false)), "1:0:1:0:"), inf(bound(10, only(intP+" slice", true)), "1:0:1:0:7", intP, "basic:2 slice"),
		inf(bound(10, only(intQ+" pointer", false))+" "+bound(11, only(intP+" pointer", false)), "2:0:1:0:"),
		inf(bound(10, only(intQ+" pointer", false))+" "+bound(11, only(intP+" pointer", false)), "3:0:1:0:7", intR, "basic:2"),
		inf(bound(11, only(intP+" pointer", false))+" "+bound(10, only(intQ+" slice", false)), "2:0:1:0:"),
		inf(bound(10, only("load:6 "+intP+" inst:1:0", false)), "1:0:1:0:"),
		inf(bound(10, only(intP+" param:1: sig:1:0:0:0:0:0", false)), "1:0:1:0:"),
		inf(bound(10, only(intP+" field:1:f:0 struct:1", false)), "1:0:1:0:"),
		inf(bound(10, only(intP+" "+getsInt, false)), "1:0:1:0:"), inf(bound(10, only("basic:2 "+intP+" map", false)), "1:0:1:0:"),
		inf(bound(10, only(intP+" chan:0", false)), "1:0:1:0:"), inf(bound(10, only(intP+" array:2", false)), "1:0:1:0:"),
		inf(bound(10, only(intP+" var:1:a tuple:1", false)), "1:0:1:0:"),
		inf(bound(10, only(intP+" basic:2 union:2:00", false)), "1:0:1:0:"),
		inf(bound(10, only(typeless, false)), "1:0:1:0:"),
		// A generic function for an argument, whose type parameter
		// is one of those to infer: it is joined with the others,
		// and its type loses its type parameters once they are known.
		inf("", "2:0:1:0:7", plainP, genericQ), inf("", "2:0:1:0:77", intP, "basic:2", plainP, genericQ),
		inf("", "2:0:1:0:77", plainP, genericQ, intP, "basic:2"),
		inf("", "2:2:1:0:7", "niltype", "basic:2", intP, genericQ), inf("", "2:0:1:0:7", intP, genericQ),
		inf("", "2:0:1:0:77", intP, genericQ, intQ, "basic:17"),
		inf("", "2:0:1:0:7", intP, "load:11 basic:2 param:1: sig:1:0:0:0:0:1"),
		inf("", "2:0:1:0:77", intP, "load:11 basic:2 param:1: sig:1:0:0:0:0:1", intQ, "basic:17"),
		inf("", "2:0:1:0:7", "basic:2", genericQ), inf("", "2:0:1:0:7", intP+" slice", intQ+" slice"),
		// Interfaces are inferred from, or not.
		inf("", "1:0:1:0:7", intP+" "+getsInt, "load:20"), inf("", "1:0:0:0:7", intP+" "+getsInt, "load:20"),
		inf("", "1:0:1:0:7", "load:19 "+intP+" inst:1:0", "load:20"), inf("", "1:0:0:0:7", "load:19 "+intP+" inst:1:0", "load:20"),
		// Types deeper inside each other than a unifier goes.
		inf("", "1:0:1:0:7", intP+" pointer pointer "+pointers48, "basic:2 pointer pointer "+pointers48),
		// What neither inference nor the walks know: a union, a list
		// of variables, and a field without a type.
		inf("", "1:0:1:0:7", intP, "basic:2 basic:17 union:2:00"), inf("", "1:0:1:0:7", "basic:2 basic:17 union:2:00", "basic:2"),
		inf("", "1:0:1:0:7", intP, "basic:2 var:1:a tuple:1"), inf("", "1:0:1:0:7", intP, typeless),
		inf("", "1:0:1:0:7", intP+" var:1:a tuple:1", "basic:2 var:1:a tuple:1"),
		// An interface says which type parameters are in it by its
		// methods and by all of its terms.
		inf("", "1:0:1:0:7", only(intP+" slice", true), only("basic:2 slice", true)),
		inf("", "1:0:1:0:7", only("basic:2 slice", true), intP+" slice basic:2 union:2:11 iface:0:1"),
		inf("", "1:0:1:0:7", only("basic:2 slice", true), only(intP+" slice", true)),
		inf("", "1:0:1:0:7", "basic:2 "+getsInt, intP+" "+getsInt),
		// A defined type says so by its type arguments.
		inf("", "1:0:1:0:7", "load:1", "load:6 "+intP+" inst:1:0"), inf("", "1:0:1:0:7", "load:6", "load:6"),
		// What deliberate breaks showed. A field without a type that
		// only the search for types inside themselves meets, in a type
		// argument that is given and has a type parameter in the field
		// before, and one that only the search for type parameters
		// meets, in an argument.
		inf("", "2:2:1:0:7", intQ+" field:1:a:0 niltype field:1:f:0 struct:2", "niltype", intQ, "basic:2"),
		inf("", "1:0:1:0:7", "basic:2", typeless),
		// Types inside themselves through the method of an interface,
		// through an interface that it embeds and through a term.
		inf("", "2:0:1:0:77", intP, getsQ, intQ, intP+" slice"),
		inf("", "2:0:1:0:77", intP, getsQ+" iface:0:1", intQ, intP+" slice"),
		inf("", "2:0:1:0:77", intP, intQ+" slice basic:2 union:2:00 iface:0:1", intQ, intP+" slice"),
		// A type parameter that is listed twice is the later one,
		// which has no type argument.
		append(withPieces(strings.Fields("load:10 load:10 basic:2 load:10 slice basic:17 slice")), "fer:2:1:1:0:7"),
		// Two terms without a tilde that share an underlying type say
		// what that is and not what the type parameter stands for.
		inf(bound(10, "load:2 basic:2 slice union:2:00 iface:0:1"), "1:0:1:0:"),
		// An interface whose two terms both have a type parameter
		// inside, the second by a type that the first was.
		inf("", "1:0:0:0:7", intP+" slice keep:30 load:30 pointer union:2:00 iface:0:1", "basic:2"),
		// A method that the type has and that has no type yet.
		inf(bound(10, "load:4"), "1:0:1:0:7", intP, "tname:1:T basic:2 named niltype func:1:M addmethod"),
		// A field without a type that only the substitution meets,
		// in a parameter behind a field with a type parameter, and a
		// union that the search for type parameters meets only in the
		// end, behind a field that had one.
		inf("", "1:0:1:0:7", intP+" field:1:a:0 niltype field:1:f:0 struct:2", "basic:2"),
		inf("", "2:0:1:0:77", intP, intQ+" field:1:a:0 basic:2 basic:17 union:2:00 field:1:u:0 struct:2", intQ, "basic:2"),
		// An interface that embeds an instance, which is made when
		// the type argument is put in and is asked in the end for
		// what is under it.
		inf("", "2:0:1:0:77", intP, "load:8 "+intQ+" inst:1:0 iface:0:1", intQ, "basic:17"),
		// The one type of a constraint is taken in one round and held
		// against the methods in the next, so the second type
		// parameter fails first.
		inf(bound(10, emm+"basic:2 union:1:0 iface:1:1")+" "+bound(11, only("basic:2 slice", true)), "2:0:1:0:7", intQ, "basic:17"),
		inf(bound(10, emm+"basic:2 union:1:0 iface:1:1"), "1:0:1:0:"),
		// A type argument that is an interface inside itself, and a
		// parameter with one type twice that has no type parameter.
		inf(inItself("M", 30), "2:1:1:0:7", "load:31", intQ, "basic:2"),
		inf("", "1:0:1:0:7", "basic:2 slice keep:30 field:1:a:0 load:30 field:1:b:0 struct:2", "basic:2"),
		// An instance that the substitution makes inside an interface
		// and that keeps a type parameter: the last look at the type
		// is the first that asks what is under it.
		inf("", "3:0:1:0:77", intP, "load:19 "+intQ+" "+intR+" map inst:1:0 iface:0:1", intQ, "basic:2"),
		// A type inside itself behind the name of an alias.
		inf("", "2:0:1:0:77", intP, intQ+" slice alias:1:A", intQ, intP+" slice"),
		// A generic function type whose own type parameters are those
		// of the call keeps them when the type arguments are put in,
		// with none given, with one given and with two of its own.
		inf("", "2:0:1:0:77", genericQ, funcOf("basic:2", "basic:2"), intP, "basic:2"),
		inf("", "2:1:1:0:7", "basic:17", genericQ, funcOf("basic:2", "basic:2")),
		inf("", "2:0:1:0:7", intP+" "+intQ+" "+intP+" param:1: "+intQ+" param:1: sig:1:1:0:0:0:2", funcOf("basic:2", "basic:17")),
		// A generic function type whose own type parameter has no
		// constraint, which only the substitution after the
		// unification meets.
		inf("niltype tparam:1:T keep:30", "2:0:1:0:77", intP, "load:30 load:30 param:1: "+intQ+" param:1: sig:1:1:0:0:0:1", intQ, "basic:2"),
		// The one type of a constraint that has an instance inside an
		// interface: only the last look at it asks what is under the
		// instance.
		inf(bound(10, only("load:19 basic:2 inst:1:0 iface:0:1 field:1:f:0 struct:1", false)), "1:0:1:0:"),
		// An instance of GJ[H any] interface{ M() } over a type
		// parameter that stays unknown, in a struct behind a field
		// with a type parameter: the walks before the last end at
		// that field, and the last finds no type parameter in what is
		// under the instance.
		inf("tname:1:GJ niltype named load:9 settparams:1 "+wantsM+" setunder keep:30", "3:0:1:0:77", intP,
			intQ+" field:1:a:0 load:30 "+intR+" inst:1:0 iface:0:1 field:1:f:0 struct:2", intQ, "basic:2"),
		// A tuple behind the name of an alias, which only the search
		// for types inside themselves takes for no type.
		inf("", "1:0:1:0:7", intP, "basic:2 var:1:a tuple:1 field:1:f:0 struct:1 alias:1:A"),
		// An interface that embeds a type parameter has no type set.
		// A checker does not ask for the set of the interface that a
		// substitution makes of it: not for the text of a mismatch,
		// and not while a field before it has a type parameter.
		inf("", "1:0:1:0:77", intP, "basic:2", intP+" field:1:a:0 "+getP+" load:9 iface:1:1 field:1:f:0 struct:2", "basic:17"),
		inf("", "3:0:1:0:77", intP, intR+" field:1:a:0 "+getQ+" load:9 iface:1:1 field:1:f:0 struct:2", intQ, "basic:2"),
		// A term with one type twice that has no type parameter.
		inf("", "1:0:1:0:7", "basic:2 slice keep:30 field:1:a:0 load:30 field:1:b:0 struct:2 union:1:0 iface:0:1", "basic:2"),
	}
}

// funcOf is the function type of one parameter and one result.
func funcOf(param, result string) string {
	return param + " param:1: " + result + " param:1: sig:1:1:0:0:0:0"
}

// inferring makes the random programs of inference.
type inferring struct {
	unifying
	// setup are the words that set the constraints.
	setup []string
}

// limited gives the type parameter at a constraint, and with it what
// the type parameter stands for in the arguments, where another type
// parameter is in the constraint that is not before it.
func (g *inferring) limited(at int) {
	other := g.random.IntN(g.bound)
	about := g.leaf()
	if g.random.IntN(4) > 0 {
		about = &shape{bound: 1 + other}
	}
	words := strings.Join(g.plain(about, false), " ")
	tilde := g.random.IntN(3) > 0
	stands := g.stands[at]
	var constraint string
	switch g.random.IntN(16) {
	case 0, 1, 2:
		constraint, stands = only(words+" slice", tilde), &shape{kind: "slice", kids: []*shape{about}}
	case 3:
		constraint, stands = only(words+" pointer", tilde), &shape{kind: "pointer", kids: []*shape{about}}
	case 4:
		constraint, stands = only(words+" param:1: sig:1:0:0:0:0:0", tilde), &shape{kind: "func:0", kids: []*shape{about}}
	case 5:
		constraint, stands = "load:4", &shape{words: []string{"load:3", "load:17", "load:16", "basic:2"}[g.random.IntN(4)]}
	case 6:
		constraint = words + " param:1: sig:0:1:0:0:0:0 func:1:Get iface:1:0"
		stands = &shape{words: []string{"load:20", "load:19 basic:2 inst:1:1", "basic:2 " + getsInt, "load:3"}[g.random.IntN(4)]}
	case 7:
		constraint = "univ:comparable"
	case 8:
		constraint = "basic:2 basic:17 union:2:11 iface:0:1"
	case 9:
		constraint, stands = only("basic:2", tilde), &shape{words: "basic:2"}
	case 10:
		// A type parameter is its own constraint through the ones
		// before it at most: Go does not come back from a circle.
		if about.bound > at {
			about = g.leaf()
		}
		constraint = strings.Join(g.plain(about, false), " ")
	case 11:
		constraint, stands = emm+words+" slice union:1:1 iface:1:1", &shape{kind: "slice", kids: []*shape{about}}
	case 12:
		constraint = words + " chan:0 " + words + " chan:2 union:2:11 iface:0:1"
		stands = &shape{kind: "chan:2", kids: []*shape{about}}
	case 13:
		constraint = words + " slice " + words + " slice union:2:" + []string{"11", "10", "00"}[g.random.IntN(3)] + " iface:0:1"
		stands = &shape{kind: "slice", kids: []*shape{about}}
	case 14:
		constraint, stands = only("basic:2 "+words+" map", tilde), &shape{kind: "map", kids: []*shape{{words: "basic:2"}, about}}
	default:
		constraint, stands = only("load:6 "+words+" inst:1:0", tilde), &shape{kind: "inst:6", kids: []*shape{about}}
	}
	g.setup = append(g.setup, strings.Fields(bound(10+at, constraint))...)
	if about.bound == 0 || other > at {
		g.stands[at] = stands
	}
}

// argument makes the type of the argument for a parameter and its
// mode: mostly what the parameter is with what the type parameters
// stand for, now and then an untyped constant, nil, or an invalid
// operand.
func (g *inferring) argument(param *shape) ([]string, byte) {
	mode := "7777754"[g.random.IntN(7)]
	choice := g.random.IntN(40)
	untyped := choice < 5
	if param.bound > 0 {
		untyped = choice < 12
	}
	switch {
	case untyped:
		kinds := []string{untypedInt, untypedInt, untypedInt, untypedFloat, untypedFloat, "basic:21", "basic:23", untypedText, "basic:19"}
		return []string{kinds[g.random.IntN(len(kinds))]}, "44447"[g.random.IntN(5)]
	case choice == 12:
		return []string{untypedNil}, "77774"[g.random.IntN(5)]
	case choice == 13:
		return g.write(param, true), '0'
	}
	return g.write(param, true), mode
}

// generic makes a parameter of a function type and for its argument
// a generic function over the last type parameter, as the checker
// passes one: its type parameter is among those to infer.
func (g *inferring) generic() (param, arg []string) {
	last := &shape{bound: g.bound}
	was := g.bound
	// The parameter is made of the other type parameters.
	g.bound--
	kids := []*shape{g.pattern(1)}
	if g.random.IntN(2) == 0 {
		kids = append(kids, g.pattern(1))
	}
	g.bound = was
	kind := fmt.Sprint("func:", len(kids)-1)
	param = g.write(&shape{kind: kind, kids: kids}, false)
	arg = append([]string{fmt.Sprint("load:", 9+g.bound)}, g.plain(&shape{kind: kind, kids: []*shape{last, last}[:len(kids)]}, false)...)
	arg[len(arg)-1] = strings.TrimSuffix(arg[len(arg)-1], "0") + "1"
	return param, arg
}

// program makes a program of inference: up to three type parameters,
// some with a constraint and some with a type argument, and up to
// five parameters with their arguments. A type parameter that no
// parameter and no constraint names mostly gets a parameter of its
// own.
func (g *inferring) program() []string {
	g.bound = 1 + g.random.IntN(3)
	g.stands, g.setup = nil, nil
	for range g.bound {
		g.stands = append(g.stands, g.leaf())
	}
	for at := range g.bound {
		if g.random.IntN(5) < 2 {
			g.limited(at)
		}
	}
	program := append([]string{}, g.setup...)
	for at := range g.bound {
		program = append(program, fmt.Sprint("load:", 10+at))
	}
	given := 0
	if g.random.IntN(4) == 0 {
		given = 1 + g.random.IntN(g.bound)
	}
	for at := range given {
		switch g.random.IntN(6) {
		case 0, 1:
			program = append(program, "niltype")
		case 2:
			program = append(program, g.write(g.leaf(), false)...)
		default:
			program = append(program, g.write(g.stands[at], false)...)
		}
	}
	modes := ""
	var params []*shape
	for pair := 0; pair < 3 && g.random.IntN(6-pair) > 0; pair++ {
		param := g.pattern(2)
		if g.random.IntN(3) == 0 {
			param = &shape{bound: 1 + g.random.IntN(g.bound)}
		}
		params = append(params, param)
	}
	for at := range g.bound {
		named := strings.Contains(strings.Join(g.setup, " "), fmt.Sprint(" load:", 10+at, " "))
		for _, param := range params {
			named = named || param.names(1+at)
		}
		if !named && g.random.IntN(5) > 0 {
			params = append(params, &shape{bound: 1 + at})
		}
	}
	for _, param := range params {
		arg, mode := g.argument(param)
		program = append(append(program, g.write(param, false)...), arg...)
		modes += string(mode)
	}
	if g.bound > 1 && g.random.IntN(8) == 0 {
		param, arg := g.generic()
		program = append(append(program, param...), arg...)
		modes += "7"
	}
	inter := 1
	if g.random.IntN(5) == 0 {
		inter = 0
	}
	return withPieces(append(program, fmt.Sprintf("fer:%d:%d:%d:%d:%s", g.bound, given, inter, g.random.IntN(2), modes)))
}

// names says whether a shape has the type parameter bound in it.
func (s *shape) names(bound int) bool {
	for _, kid := range s.kids {
		if kid.names(bound) {
			return true
		}
	}
	return s.bound == bound
}

// fixedInfer records the programs of inference that every recording
// has.
func (r *recorder) fixedInfer() {
	for _, program := range writtenInfer() {
		r.record("infer", program, observeInfer)
	}
}
