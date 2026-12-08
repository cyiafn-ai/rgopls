package main

import (
	"fmt"
	"math"
	"math/big"
	"math/bits"
	"strings"
)

// edges records the operations at the values where an answer turns.
// Random operands rarely reach them, and every one was found by
// breaking the code on purpose and seeing the records still agree.
func edges(r *recorder, long bool) {
	intEdges(r)
	squareEdges(r)
	divisionEdges(r)
	floatEdges(r)
	limitEdges(r, long)
}

// edgeInts are zero, the smallest numbers of either sign, and the
// numbers around the ends of the 64-bit integers.
var edgeInts = []string{
	"0", "1", "-1", "2", "-3", "9223372036854775807", "-9223372036854775808", "18446744073709551615",
	"18446744073709551616", "-18446744073709551617", "170141183460469231731687303715884105729",
}

// number reads a text of the tables here.
func number(text string) *big.Int {
	x, ok := new(big.Int).SetString(text, 0)
	if !ok {
		panic("not a number: " + text)
	}
	return x
}

// intEdges records every operation on every pair of edgeInts, and
// every operation on one integer on the numbers around them.
func intEdges(r *recorder) {
	for _, x := range edgeInts {
		for _, y := range edgeInts {
			for _, binary := range intBinaries {
				binary.record(r, number(x), number(y), x, y)
			}
		}
		for _, beside := range []int64{-1, 0, 1} {
			x := new(big.Int).Add(number(x), big.NewInt(beside))
			for _, unary := range intUnaries {
				r.record(func() string { return unary.apply(x) }, unary.name, x.String())
			}
		}
	}
}

// squareEdges records numbers times themselves around the twelve
// words from which Go, and the port, compute a square in a way of its
// own: with every word full, where each step carries, with one bit at
// each end, and with words of no pattern.
func squareEdges(r *recorder) {
	for _, length := range []int{11, 12, 13, 16, 40} {
		full, ends, mixed := make([]uint64, length), make([]uint64, length), make([]uint64, length)
		word := uint64(length)
		for i := range length {
			full[i] = math.MaxUint64
			word = word*0x9e3779b97f4a7c15 + 0x7f4a7c15
			mixed[i] = word
		}
		ends[0], ends[length-1] = 1<<63, ends[length-1]|1
		for _, x := range []*big.Int{joined(full...), joined(ends...), joined(mixed...)} {
			for _, x := range []*big.Int{x, new(big.Int).Neg(x)} {
				text := strings.Replace("0x"+x.Text(16), "0x-", "-0x", 1)
				r.record(func() string { return show(new(big.Int).Mul(x, x)) }, "int.sqr", text)
			}
			over := new(big.Rat).SetFrac(x, new(big.Int).Add(x, big.NewInt(1)))
			r.record(func() string { return new(big.Rat).Mul(over, over).String() }, "rat.sqr", over.String())
		}
	}
}

// divide records the quotient and the remainder of x by y, in
// hexadecimal.
func divide(r *recorder, x, y *big.Int) {
	texts := []string{"0x" + x.Text(16), "0x" + y.Text(16)}
	intBinaries[3].record(r, x, y, texts...)
	intBinaries[4].record(r, x, y, texts...)
}

// joined returns the number of the words given, the highest first.
func joined(words ...uint64) *big.Int {
	x := new(big.Int)
	for _, word := range words {
		x.Lsh(x, 64).Or(x, new(big.Int).SetUint64(word))
	}
	return x
}

// divisionEdges records the divisions where a guess at a word of the
// quotient is one off and has to be mended.
func divisionEdges(r *recorder) {
	// Two words by one. The guess is the high word of the dividend
	// times the reciprocal of the divisor, plus the dividend: here the
	// low words of the two add up to a word of ones, or to one more,
	// which carries.
	divisors := []uint64{1 << 63, 1<<63 + 1, 1<<64 - 1, 1<<64 - 2, 0xaaaaaaaaaaaaaaab, 0xc000000000000000, 0x9e3779b97f4a7c15}
	for _, divisor := range divisors {
		reciprocal, _ := bits.Div64(^divisor, math.MaxUint64, divisor)
		for _, high := range []uint64{1, 2, divisor - 1, divisor / 2, divisor / 3, 0x0123456789abcdef} {
			_, product := bits.Mul64(reciprocal, high)
			for _, low := range []uint64{^product, ^product + 1, ^product - 1} {
				divide(r, joined(high, low), new(big.Int).SetUint64(divisor))
			}
		}
	}
	// By two words or more. The guess from the top words is one too
	// large, and the divisor goes into the dividend exactly or all but.
	longs := []*big.Int{
		joined(1<<63, 1<<64-1), joined(1<<63, 1<<64-2), joined(1<<63+1, 1<<64-1), joined(1<<64-1, 1<<64-1),
		joined(1<<63, 1<<64-1, 0), joined(1<<63, 1<<64-1, 1<<64-1), joined(1<<62, 1<<64-1),
	}
	for _, divisor := range longs {
		for _, quotient := range []*big.Int{
			joined(1<<63 + 1), joined(1<<63 + 2), joined(1<<64 - 2), joined(1<<64 - 1), joined(3 << 62),
			joined(1<<63+1, 1<<64-1), joined(1<<64-1, 1<<63+1, 0),
		} {
			product := new(big.Int).Mul(divisor, quotient)
			for _, beside := range []int64{-1, 0, 1} {
				divide(r, new(big.Int).Add(product, big.NewInt(beside)), divisor)
			}
		}
	}
}

// edgeFloats are the bits of the floats that are no number, of the
// zeros, and of the ends of each kind of float.
var edgeFloats = []uint64{
	0x7ff0000000000000, 0xfff0000000000000, 0x7ff8000000000001, 0xfff8000000000000, 0x7ff0000000000001, 0, 1 << 63, 1,
	1<<63 | 1, 1<<52 - 1, 1 << 52, 0x7fefffffffffffff, 0xffefffffffffffff, 0x3ff0000000000000, 0xbff0000000000000,
}

// floatEdges records the conversions between fractions and the floats
// of a machine where rounding decides: below the normal numbers, at
// the middle between two floats, and at the largest float.
func floatEdges(r *recorder) {
	for _, bits := range edgeFloats {
		recordFromFloat(r, bits)
		recordFloatFromFloat(r, bits)
	}
	nearest := func(text string) {
		x, ok := new(big.Rat).SetString(text)
		if !ok || strings.Contains(text, " ") {
			return
		}
		recordNearest(r, "rat.f64", x, text)
		recordNearest(r, "rat.f32", x, text)
	}
	for _, text := range ratTexts {
		nearest(text)
	}
	// Quarters and eighths of the smallest float of each kind.
	for _, smallest := range []int{1074, 149} {
		for part := range 5 {
			for count := range 41 {
				nearest(fmt.Sprintf("0x%xp-%d", count, smallest+part))
			}
			nearest(fmt.Sprintf("-0x3p-%d", smallest+part))
		}
	}
	// Mantissas of about two bits more than a float holds, which end
	// in every way that rounds, at every kind of exponent.
	for _, kind := range []struct {
		top       uint
		exponents []int
	}{
		{54, []int{0, -60, -1100, -1128, 969, 970}}, {25, []int{0, -30, -170, -175, 102, 103}},
		{52, []int{0}}, {53, []int{0}}, {55, []int{0}}, {23, []int{0}}, {24, []int{0}}, {26, []int{0}},
	} {
		for _, low := range []uint64{0, 1, 2, 3, 5, 6, 7, 1<<kind.top - 3, 1<<kind.top - 2, 1<<kind.top - 1} {
			mantissa := 1<<kind.top + low
			for _, exponent := range kind.exponents {
				nearest(fmt.Sprintf("0x%xp%d", mantissa, exponent))
			}
			// The same with a remainder.
			nearest(fmt.Sprintf("%d/3", mantissa*3+1))
			nearest(fmt.Sprintf("%d/%d", mantissa*3+1, 3<<40))
		}
	}
	bigFloatEdges(r)
}

// bigFloatEdges records what a random float rarely shows of a
// big.Float: numbers that end in whole words of zeros, and one value
// written in two ways.
func bigFloatEdges(r *recorder) {
	// What is cut off an integer is zeros for a word or more: the
	// result is exact, and a mode that rounds up must not.
	for _, text := range []string{
		"0x100000000000000000000000010000000000000000000000000", "0x100000000000000010000000000000000",
		"0x1000000000000000000000000000000010000000000000000", "-0x100000000000000010000000000000000",
		"0x180000000000000000000000000000000",
	} {
		x := number(text)
		for _, prec := range []uint{1, 2, 37, 64, 65, 100, 101, 129, 136} {
			for _, mode := range []big.RoundingMode{big.ToNearestEven, big.ToZero, big.AwayFromZero} {
				t := target{prec, mode}
				r.record(func() string { return exact(t.float().SetInt(x)) }, "float.fromint", append(t.operands(), text)...)
			}
		}
	}
	// One value, with and without a word of zeros below its digits.
	same := []string{"0x18000000000000000p0", "0x.cp+65", "0x.c0000000000000000000000000000000p+65", "0x3p63"}
	other := []string{"0x18000000000000001p0", "0x.bfffffffffffffffffp+65", "-0x.cp+65", "0x.cp+66", "0", "+Inf", "-Inf"}
	for _, x := range same {
		for _, y := range append(same, other...) {
			for _, pair := range [][2]string{{x, y}, {y, x}} {
				a, b := parsed(pair[0]), parsed(pair[1])
				r.record(func() string { return fmt.Sprint(a.Cmp(b)) }, "float.cmp", pair[0], pair[1])
			}
		}
	}
	// The smallest and the largest exponent of all. Float32 and Float64
	// subtract one from the exponent in 32 bits, so the smallest wraps
	// around: such a number becomes an infinity, or a zero where the
	// rounding carries. A port must answer the same.
	for _, mantissa := range []string{"0x.8", "0x.ffffff", "0x.ffffff8", "0x.fffffffffffff8", "0x.fffffffffffffc", "0x.ffffffffffffffff"} {
		for _, exponent := range []string{"p-2147483648", "p-2147483647", "p2147483646", "p2147483647"} {
			for _, sign := range []string{"", "-"} {
				x := parsed(sign + mantissa + exponent)
				recordFloatBits(r, "float.f32", true, x)
				recordFloatBits(r, "float.f64", false, x)
			}
		}
	}
	// Decimal literals at the precisions of the floats of a machine.
	for _, text := range []string{"0.1", "0.3", "1e23", "1e-5", "123456789.123456789e-30", "1e", "0x1p-2"} {
		floatParse(r, target{53, big.ToNearestEven}, text)
		floatParse(r, target{24, big.ToNearestEven}, text)
	}
}

// parsed reads a float of the tables here, at a precision that holds it.
func parsed(text string) *big.Float {
	x, _, err := big.ParseFloat(text, 0, 1000, big.ToNearestEven)
	if err != nil {
		panic(text + ": " + err.Error())
	}
	return x
}

// limitEdges records whether SetString reads a text at its limits: a
// million decimal places and ten million binary ones. The decimal
// limit takes seconds to reach and is left to the long files.
func limitEdges(r *recorder, long bool) {
	for _, text := range ratLimits {
		ratReads(r, text)
	}
	for _, text := range []string{"1p10000000", "1p-10000000", "-0x1p10000000", "0x.8p10000000", "0x.8p10000001"} {
		ratReads(r, text)
	}
	if !long {
		return
	}
	for _, text := range []string{"1e1000000", "1e-1000000", "0.1e1000001", "0.1e-1000000"} {
		ratReads(r, text)
	}
}
