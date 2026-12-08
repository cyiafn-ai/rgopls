package main

import (
	"encoding/hex"
	"fmt"
	"go/constant"
	"math"
	"math/big"
	"strings"
)

// all is everything that is observed of a value.
var all = []string{"value", "string", "nums", "misc"}

// brief is what is observed where the records are many.
var brief = []string{"value"}

// observations are the things to observe of a value, by their words.
var observations = map[string]func(constant.Value) string{
	// The kind, the form that holds the value, and its exact text.
	"value": func(v constant.Value) string {
		return fmt.Sprintf("%d %s %s", v.Kind(), form(v), v.ExactString())
	},
	"string": constant.Value.String,
	// Sign, BitLen, Int64Val, Uint64Val, Float32Val and Float64Val,
	// each "panic" where it panics.
	"nums": func(v constant.Value) string {
		return strings.Join([]string{
			guarded(func() string { return fmt.Sprint(constant.Sign(v)) }),
			guarded(func() string { return fmt.Sprint(constant.BitLen(v)) }),
			guarded(func() string { n, exact := constant.Int64Val(v); return fmt.Sprint(n, ",", exact) }),
			guarded(func() string { n, exact := constant.Uint64Val(v); return fmt.Sprint(n, ",", exact) }),
			guarded(func() string {
				f, exact := constant.Float32Val(v)
				return fmt.Sprintf("%08x,%t", math.Float32bits(f), exact)
			}),
			guarded(func() string {
				f, exact := constant.Float64Val(v)
				return fmt.Sprintf("%016x,%t", math.Float64bits(f), exact)
			}),
		}, " ")
	},
	// BoolVal, StringVal, Bytes and Val, each "panic" where it panics.
	"misc": func(v constant.Value) string {
		return strings.Join([]string{
			guarded(func() string { return fmt.Sprint(constant.BoolVal(v)) }),
			guarded(func() string { return "s" + escape(constant.StringVal(v)) }),
			guarded(func() string { return "b" + hex.EncodeToString(constant.Bytes(v)) }),
			guarded(func() string { return val(constant.Val(v)) }),
		}, " ")
	},
}

// guarded returns what read returns, or "panic".
func guarded(read func() string) (text string) {
	defer func() {
		if recover() != nil {
			text = "panic"
		}
	}()
	return read()
}

// form names the type that holds a value, and for a complex value the
// types of its parts.
func form(v constant.Value) string {
	name := strings.TrimPrefix(strings.TrimPrefix(fmt.Sprintf("%T", v), "*"), "constant.")
	if name == "complexVal" {
		return fmt.Sprintf("complexVal(%s,%s)", form(constant.Real(v)), form(constant.Imag(v)))
	}
	return name
}

// val writes what Val returns.
func val(held any) string {
	switch held := held.(type) {
	case nil:
		return "nil"
	case bool:
		return fmt.Sprint("bool:", held)
	case string:
		return "string:" + escape(held)
	case int64:
		return fmt.Sprint("int64:", held)
	case *big.Int:
		return "Int:" + held.String()
	case *big.Rat:
		return "Rat:" + held.String()
	case *big.Float:
		return "Float:" + held.Text('p', 0)
	}
	return fmt.Sprintf("%T", held)
}
