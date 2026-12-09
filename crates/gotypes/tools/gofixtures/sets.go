package main

import (
	"fmt"
	"go/types"
	"runtime/debug"
	"strings"
	"unsafe"
)

// The predicates of go/types that it does not export. The linker joins
// them only with -ldflags=-checklinkname=0.

//go:linkname hasNil go/types.hasNil
func hasNil(t types.Type) bool

//go:linkname isBasic go/types.isBasic
func isBasic(t types.Type, info types.BasicInfo) bool

//go:linkname allBasic go/types.allBasic
func allBasic(t types.Type, info types.BasicInfo) bool

//go:linkname hasName go/types.hasName
func hasName(t types.Type) bool

//go:linkname isTypeLit go/types.isTypeLit
func isTypeLit(t types.Type) bool

//go:linkname isTyped go/types.isTyped
func isTyped(t types.Type) bool

//go:linkname isUntypedNumeric go/types.isUntypedNumeric
func isUntypedNumeric(t types.Type) bool

//go:linkname isTypeParam go/types.isTypeParam
func isTypeParam(t types.Type) bool

//go:linkname isGeneric go/types.isGeneric
func isGeneric(t types.Type) bool

//go:linkname isValid go/types.isValid
func isValid(t types.Type) bool

//go:linkname maxType go/types.maxType
func maxType(x, y types.Type) types.Type

//go:linkname typeSet go/types.(*Interface).typeSet
func typeSet(t *types.Interface) unsafe.Pointer

//go:linkname typeSetString go/types.(*_TypeSet).String
func typeSetString(s unsafe.Pointer) string

// skipped is the answer of a record that is not written.
const skipped = "\x00skipped"

// bits writes one digit for each flag.
func bits(flags ...bool) string {
	var out strings.Builder
	for _, flag := range flags {
		if flag {
			out.WriteByte('1')
		} else {
			out.WriteByte('0')
		}
	}
	return out.String()
}

// infos writes which flags of a basic type a predicate holds for.
func infos(t types.Type, holds func(types.Type, types.BasicInfo) bool) int {
	mask := 0
	for bit := range 7 {
		if holds(t, types.BasicInfo(1<<bit)) {
			mask |= 1 << bit
		}
	}
	return mask
}

// setText is the text of a type set, in ASCII.
func setText(iface *types.Interface) string {
	text := typeSetString(typeSet(iface))
	text = strings.ReplaceAll(text, "∅", "none")
	return strings.ReplaceAll(text, "𝓤", "all")
}

// observeSet runs a program and returns what the predicates and the
// type set say of its result.
func observeSet(_ string, program []string) (answer string) {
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
	answer = fmt.Sprintf("c=%t n=%t is=%02x all=%02x f=%s d=%s",
		types.Comparable(t), hasNil(t), infos(t, isBasic), infos(t, allBasic),
		bits(hasName(t), isTypeLit(t), isTyped(t), isUntypedNumeric(t), types.IsInterface(t),
			isTypeParam(t), isGeneric(t), isValid(t)),
		types.TypeString(types.Default(t), types.RelativeTo(m.pkgs[1])))
	if iface, ok := t.Underlying().(*types.Interface); ok {
		answer += " s=" + setText(iface)
	}
	return answer
}

// observeSame runs a program and returns whether the two types on top
// of its stack are identical.
func observeSame(_ string, program []string) (answer string) {
	defer func() {
		if recover() != nil {
			answer = "panic"
			// Go substitutes in the whole of a generic function type
			// before it compares, and panics for what it never gets to.
			if comparedGeneric(string(debug.Stack())) {
				answer = skipped
			}
		}
	}()
	top, m := run(program)
	x := m.typ()
	y, _ := top.(types.Type)
	max := "nil"
	if t := maxType(x, y); t != nil {
		max = t.String()
	}
	return fmt.Sprintf("%t %t %t max=%s", types.Identical(x, y), types.Identical(y, x),
		types.IdenticalIgnoreTags(x, y), max)
}

// comparedGeneric reports whether the stack of a panic shows Go
// substituting in a generic function type to compare it with another.
func comparedGeneric(stack string) bool {
	_, after, found := strings.Cut(stack, "go/types.(*Checker).subst(")
	for found {
		lines := strings.SplitN(after, "\n", 4)
		if len(lines) > 2 && strings.HasPrefix(lines[2], "go/types.(*comparer).identical(") {
			return true
		}
		_, after, found = strings.Cut(after, "go/types.(*Checker).subst(")
	}
	return false
}
