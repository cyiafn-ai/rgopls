// Command gobench times go/constant on the cases of examples/bench.rs
// and prints the same lines, so that the two outputs join line by line.
package main

import (
	"go/constant"
	"go/token"
	"math/bits"

	"rgopls.local/stopwatch"
)

const (
	wideText = "115792089237316195423570985008687907853269984665640564039457584007908834671663"
	piText   = "3.14159265358979323846264338327950288419716939937510582097494459"
	eText    = "2.71828182845904523536028747135266249775724709369995957496696763"
)

func literal(text string, kind token.Token) constant.Value {
	return constant.MakeFromLiteral(text, kind, 0)
}

// work returns the work of a result: the bits of an integer, and the
// number of the kind of any other value.
func work(value constant.Value) int {
	if value.Kind() == constant.Int {
		return constant.BitLen(value)
	}
	return int(value.Kind())
}

func flag(truth bool) int {
	if truth {
		return 1
	}
	return 0
}

func literals() {
	cases := []struct {
		name, text string
		kind       token.Token
	}{
		{"literal/int", "42", token.INT},
		{"literal/int/wide", wideText, token.INT},
		{"literal/float", "0.1", token.FLOAT},
		{"literal/float/pi", piText, token.FLOAT},
		{"literal/float/huge", "1e5000", token.FLOAT},
		{"literal/imag", "2.5i", token.IMAG},
		{"literal/char", `'\n'`, token.CHAR},
		{"literal/string", `"hello, world\n"`, token.STRING},
	}
	for _, c := range cases {
		stopwatch.Report(c.name, func() int { return work(literal(c.text, c.kind)) })
	}
}

func ints() {
	forty, two, seven := constant.MakeInt64(40), constant.MakeInt64(2), constant.MakeInt64(7)
	most := constant.MakeInt64(1<<63 - 1)
	wide := literal(wideText, token.INT)
	binary := func(x constant.Value, op token.Token, y constant.Value) int {
		return work(constant.BinaryOp(x, op, y))
	}
	stopwatch.Report("int/add", func() int { return binary(forty, token.ADD, two) })
	stopwatch.Report("int/add/overflow", func() int { return binary(most, token.ADD, two) })
	stopwatch.Report("int/mul", func() int { return binary(forty, token.MUL, two) })
	stopwatch.Report("int/mul/wide", func() int { return binary(wide, token.MUL, wide) })
	stopwatch.Report("int/quo", func() int { return binary(seven, token.QUO, two) })
	stopwatch.Report("int/quoint", func() int { return binary(seven, token.QUO_ASSIGN, two) })
	stopwatch.Report("int/rem/wide", func() int { return binary(wide, token.REM, most) })
	stopwatch.Report("int/shl", func() int { return work(constant.Shift(seven, token.SHL, 100)) })
	stopwatch.Report("int/neg", func() int { return work(constant.UnaryOp(token.SUB, forty, 0)) })
	stopwatch.Report("int/cmp", func() int { return flag(!constant.Compare(forty, token.LSS, two)) })
	stopwatch.Report("int/i64", func() int {
		small, _ := constant.Int64Val(forty)
		return bits.OnesCount64(uint64(small))
	})
}

func fractions() {
	pi, e := literal(piText, token.FLOAT), literal(eText, token.FLOAT)
	huge, tiny := literal("1e5000", token.FLOAT), literal("3e-5000", token.FLOAT)
	turn := literal("2.5i", token.IMAG)
	complex := constant.BinaryOp(pi, token.ADD, turn)
	binary := func(x constant.Value, op token.Token, y constant.Value) int {
		return work(constant.BinaryOp(x, op, y))
	}
	stopwatch.Report("rat/add", func() int { return binary(pi, token.ADD, e) })
	stopwatch.Report("rat/mul", func() int { return binary(pi, token.MUL, e) })
	stopwatch.Report("rat/square", func() int { return binary(pi, token.MUL, pi) })
	stopwatch.Report("rat/quo", func() int { return binary(pi, token.QUO, e) })
	stopwatch.Report("rat/cmp", func() int { return flag(!constant.Compare(pi, token.LSS, e)) })
	stopwatch.Report("rat/toint", func() int { return work(constant.ToInt(pi)) })
	stopwatch.Report("rat/f64", func() int {
		float, _ := constant.Float64Val(pi)
		return flag(float > 3)
	})
	stopwatch.Report("rat/string", func() int { return len(pi.String()) })
	stopwatch.Report("rat/exact", func() int { return len(pi.ExactString()) })
	stopwatch.Report("rat/tofloat", func() int { return work(constant.ToFloat(e)) })
	stopwatch.Report("float/add", func() int { return binary(huge, token.ADD, huge) })
	stopwatch.Report("float/mul", func() int { return binary(huge, token.MUL, tiny) })
	stopwatch.Report("float/quo", func() int { return binary(huge, token.QUO, tiny) })
	stopwatch.Report("float/string", func() int { return len(huge.String()) })
	stopwatch.Report("complex/add", func() int { return binary(complex, token.ADD, turn) })
	stopwatch.Report("complex/mul", func() int { return binary(complex, token.MUL, complex) })
	stopwatch.Report("complex/quo", func() int { return binary(complex, token.QUO, turn) })
}

func stringsCases() {
	hello, world := literal(`"hello, "`, token.STRING), literal(`"world"`, token.STRING)
	joined := func(parts int) int {
		all := hello
		for range parts {
			all = constant.BinaryOp(all, token.ADD, world)
		}
		return len(constant.StringVal(all))
	}
	stopwatch.Report("string/add", func() int { return joined(1) })
	stopwatch.Report("string/chain", func() int { return joined(1000) })
	stopwatch.Report("string/cmp", func() int { return flag(constant.Compare(hello, token.LSS, world)) })
	stopwatch.Report("string/show", func() int { return len(hello.String()) })
}

func main() {
	literals()
	ints()
	fractions()
	stringsCases()
}
