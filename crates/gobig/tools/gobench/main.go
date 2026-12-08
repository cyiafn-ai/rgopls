// Command gobench times math/big on the cases of examples/bench.rs and
// prints the same lines, so that the two outputs join line by line.
//
// Each operation writes into a new number, as go/constant calls
// math/big: it never reuses the memory of an operand.
package main

import (
	"math/big"

	"rgopls.local/stopwatch"
)

const (
	wideText   = "115792089237316195423570985008687907853269984665640564039457584007908834671663"
	narrowText = "170141183460469231731687303715884105727"
	piText     = "3.14159265358979323846264338327950288419716939937510582097494459"
	eText      = "2.71828182845904523536028747135266249775724709369995957496696763"
	largeText  = piText + "e5000"
	besideText = eText + "e5000"
	smallText  = eText + "e-4000"
)

func parseInt(text string) *big.Int {
	x, ok := new(big.Int).SetString(text, 0)
	if !ok {
		panic(text)
	}
	return x
}

func parseRat(text string) *big.Rat {
	x, ok := new(big.Rat).SetString(text)
	if !ok {
		panic(text)
	}
	return x
}

func bits(x *big.Rat) int {
	return x.Num().BitLen() + x.Denom().BitLen()
}

func flag(truth bool) int {
	if truth {
		return 1
	}
	return 0
}

func ints() {
	wide, narrow := parseInt(wideText), parseInt(narrowText)
	square := new(big.Int).Mul(wide, wide)
	huge := new(big.Int).Lsh(big.NewInt(1), 4096)
	huge.Sub(huge, wide)
	stopwatch.Report("int/parse", func() int { return parseInt(wideText).BitLen() })
	stopwatch.Report("int/print", func() int { return len(wide.String()) })
	stopwatch.Report("int/add", func() int { return new(big.Int).Add(wide, narrow).BitLen() })
	stopwatch.Report("int/mul", func() int { return new(big.Int).Mul(wide, narrow).BitLen() })
	stopwatch.Report("int/quo", func() int { return new(big.Int).Quo(square, narrow).BitLen() })
	stopwatch.Report("int/shl", func() int { return new(big.Int).Lsh(wide, 70).BitLen() })
	stopwatch.Report("int/mul/4096", func() int { return new(big.Int).Mul(huge, huge).BitLen() })
	stopwatch.Report("int/quo/4096", func() int { return new(big.Int).Quo(huge, wide).BitLen() })
}

func rats() {
	pi, e := parseRat(piText), parseRat(eText)
	third, tenth := big.NewRat(1, 3), big.NewRat(1, 10)
	wide := parseInt(wideText)
	huge := new(big.Int).Lsh(big.NewInt(1), 4000)
	huge.Sub(huge, wide)
	denom := new(big.Int).Mul(wide, wide)
	large := new(big.Rat).SetFrac(huge, denom.Add(denom, huge))
	stopwatch.Report("rat/parse/pi", func() int { return bits(parseRat(piText)) })
	stopwatch.Report("rat/parse/0.1", func() int { return bits(parseRat("0.1")) })
	stopwatch.Report("rat/print/pi", func() int { return len(pi.String()) })
	stopwatch.Report("rat/add/small", func() int { return bits(new(big.Rat).Add(third, tenth)) })
	stopwatch.Report("rat/mul/small", func() int { return bits(new(big.Rat).Mul(third, tenth)) })
	stopwatch.Report("rat/add/pi", func() int { return bits(new(big.Rat).Add(pi, e)) })
	stopwatch.Report("rat/mul/pi", func() int { return bits(new(big.Rat).Mul(pi, e)) })
	stopwatch.Report("rat/quo/pi", func() int { return bits(new(big.Rat).Quo(pi, e)) })
	stopwatch.Report("rat/cmp/pi", func() int { return flag(pi.Cmp(e) > 0) })
	stopwatch.Report("rat/f64/pi", func() int {
		float, exact := pi.Float64()
		return flag(exact) + flag(float > 3)
	})
	stopwatch.Report("rat/add/4000", func() int { return bits(new(big.Rat).Add(large, pi)) })
	stopwatch.Report("rat/mul/4000", func() int { return bits(new(big.Rat).Mul(large, large)) })
}

// newFloat returns a float of the 512 bits that go/constant computes
// with.
func newFloat() *big.Float {
	return new(big.Float).SetPrec(512)
}

func parseFloat(text string) *big.Float {
	x, ok := newFloat().SetString(text)
	if !ok {
		panic(text)
	}
	return x
}

// scale returns the exponent of a float without its sign.
func scale(x *big.Float) int {
	exponent := x.MantExp(nil)
	return max(exponent, -exponent)
}

func floats() {
	large, beside, small := parseFloat(largeText), parseFloat(besideText), parseFloat(smallText)
	whole := parseFloat("1e400")
	pi := parseRat(piText)
	near := newFloat().SetRat(pi)
	stopwatch.Report("float/parse", func() int { return scale(parseFloat(largeText)) })
	stopwatch.Report("float/add", func() int { return scale(newFloat().Add(large, beside)) })
	stopwatch.Report("float/add/far", func() int { return scale(newFloat().Add(large, small)) })
	stopwatch.Report("float/mul", func() int { return scale(newFloat().Mul(large, beside)) })
	stopwatch.Report("float/quo", func() int { return scale(newFloat().Quo(large, small)) })
	stopwatch.Report("float/cmp", func() int { return flag(large.Cmp(beside) > 0) })
	stopwatch.Report("float/fromrat", func() int { return scale(newFloat().SetRat(pi)) })
	stopwatch.Report("float/int", func() int {
		whole, _ := whole.Int(nil)
		return whole.BitLen()
	})
	stopwatch.Report("float/f64", func() int {
		float, _ := near.Float64()
		return flag(float > 3)
	})
	stopwatch.Report("float/text", func() int { return len(large.Text('p', 0)) })
}

func main() {
	ints()
	rats()
	floats()
}
