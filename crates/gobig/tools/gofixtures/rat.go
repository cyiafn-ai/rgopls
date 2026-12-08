package main

import (
	"fmt"
	"math"
	"math/big"
	"strconv"
)

// ratTexts are texts that Rat.SetString reads or refuses for a reason
// of its own: the inputs of Go's own tests and more. The recorder also
// edits them.
var ratTexts = []string{
	"", "0", "-0", "1", "-1", "+1", "1/1", "-1/1", "1/-1", "1/+1", "+1/1", "4/2", "-4/2", "0/1", "0/0", "1/0", "1/",
	"/1", "1//2", "1/2/3", "0x10/0x4", "0b11/0o7", "1_0/2_0", "010/2", "1/010", "1/0x", "1/2 ", " 1/2", "1.5/2", "1/1.5",
	"1e3/2", "1/2e3", "0.5", ".5", "5.", ".", "-.5", "+.5", "1e3", "1E3", "1e+3", "1e-3", "1e", "1e+", "e3", "1e3.0",
	"1.e3", ".1e3", "0x1p3", "0x1P-3", "0x.8p1", "0x1.8p0", "0x1.8", "0x.p1", "0xp1", "0x1e3", "0x1e3p1", "1p3",
	"1p-3", "0b1p3", "0b1.1p1", "0b1e3", "0o17p1", "0o1.4p1", "0o1e3", "017", "08", "08.5", "0_8.5", "1_0.5", "1._5",
	"1_.5", "1.5_", "_1.5", "1e1_0", "1e_10", "1e10_", "1e1__0", "0x_1p1", "0x1_p1", "0x1p1_0", "0x1p_10",
	"1e1000", "1e-1000",
	"0.0000000000000000000001", "123456789012345678901234567890.123456789012345678901234567890",
	"3.14159265358979323846264338327950288419716939937510582097494459",
	"2.71828182845904523536028747135266249775724709369995957496696763e100", "1e23", "8.41e21", "1.7976931348623157e308",
	"1.797693134862315808e308", "4.9406564584124654e-324", "2.4703282292062327e-324", "2.2250738585072014e-308",
	"5e-324", "0x1p1024", "0x1p-1075", "0x1.fffffffffffff8p1023", "0x1.fffffffffffff7p1023", "0x1.fffffep127",
	"0x1.ffffffp127", "0x1p-150", "0x1.8p-150", "0x1p-149", "inf", "Inf", "NaN", "0x", "0b", "0o", "0b1.2", "0o1.8",
	"1.2.3", "1..2", "..1", "1e1", "2e0", "1.5e2", "0x1.8p1/2", "1/3", "-1/3", "2/6", "22/7", "-355/113", "18446744073709551616/18446744073709551615", "1.0/2",
}

// ratLimits are texts with exponents at the limits of SetString. They
// are recorded as they are and never edited: an edit could make an
// exponent just inside a limit, and a number of millions of digits.
var ratLimits = []string{
	"1e1000001", "1e-1000001", "1p10000001", "1p-10000001", "0x1p-10000001", "0.1e1000002", "0x0.1p10000005",
	"1e9223372036854775807", "1e9223372036854775808", "1e-9223372036854775808", "1e-9223372036854775809",
	"0.1e-9223372036854775808", "1p9223372036854775807", "0e9223372036854775807", "0p-9223372036854775808",
	"0e9223372036854775808",
}

// rat returns a fraction of either sign, which is often an integer or
// has a power of two below.
func (r *recorder) rat() *big.Rat {
	num, denom := r.int(), r.nat()
	switch r.random.IntN(6) {
	case 0:
		denom.SetInt64(1)
	case 1:
		denom.Lsh(big.NewInt(1), uint(r.random.IntN(200)))
	case 2:
		// Close to one: the two differ in their low bits only.
		denom.Add(new(big.Int).Abs(num), big.NewInt(int64(r.random.IntN(5)-2)))
	}
	if denom.Sign() == 0 {
		denom.SetInt64(1)
	}
	return new(big.Rat).SetFrac(num, denom.Abs(denom))
}

// fraction writes x as `a/b`, at times not in lowest terms and in
// another base.
func (r *recorder) fraction(x *big.Rat) string {
	num, denom := new(big.Int).Set(x.Num()), new(big.Int).Set(x.Denom())
	if r.random.IntN(4) == 0 {
		by := big.NewInt(int64(1 + r.random.IntN(1000)))
		num.Mul(num, by)
		denom.Mul(denom, by)
	}
	return r.literal(num) + "/" + r.literal(denom)
}

// float returns the bits of a float of any size, often at a boundary.
func (r *recorder) float() uint64 {
	switch r.random.IntN(8) {
	case 0:
		return pick[uint64](r, 0, 1<<63, 1, 1<<52-1, 1<<52, 0x7fefffffffffffff, 0x7ff0000000000000,
			0xfff0000000000000, 0x7ff8000000000001, 0x3ff0000000000000, 0x36a0000000000000, 0x47efffffe0000000)
	case 1:
		// Below the normal numbers.
		return r.random.Uint64()>>12 | uint64(r.random.IntN(2))<<63
	case 2:
		// An integer.
		return math.Float64bits(float64(int64(r.word())))
	case 3:
		// In the range of float32.
		exponent := uint64(1023 - 160 + r.random.IntN(300))
		return r.random.Uint64()>>12 | exponent<<52 | uint64(r.random.IntN(2))<<63
	default:
		return r.random.Uint64()
	}
}

// beside returns a fraction at or beside a float: the float, the middle
// between it and the next one, or just off either. Such a fraction is
// where rounding to a float decides.
func (r *recorder) beside(single bool) *big.Rat {
	bits := r.float()
	value := math.Float64frombits(bits)
	next := math.Float64frombits(bits + 1)
	if single {
		low := float32(value)
		value = float64(low)
		next = float64(math.Float32frombits(math.Float32bits(low) + 1))
	}
	x, ok := new(big.Rat), false
	if _, ok = new(big.Float).SetString(fmt.Sprint(value)); !ok || math.IsInf(value, 0) || math.IsNaN(value) {
		return r.rat()
	}
	x.SetFloat64(value)
	if math.IsInf(next, 0) || math.IsNaN(next) {
		next = value * 2
	}
	y := new(big.Rat).SetFloat64(next)
	if y == nil {
		return x
	}
	middle := new(big.Rat).Add(x, y)
	middle.Quo(middle, big.NewRat(2, 1))
	tiny := new(big.Rat).SetFrac(big.NewInt(1), new(big.Int).Lsh(big.NewInt(1), uint(1200+r.random.IntN(100))))
	switch r.random.IntN(6) {
	case 0:
		return x
	case 1:
		return middle
	case 2:
		return middle.Add(middle, tiny)
	case 3:
		return middle.Sub(middle, tiny)
	case 4:
		return x.Add(x, tiny)
	default:
		return x.Sub(x, tiny)
	}
}

// ratParse records `rat.parse text`: the fraction, or ! where SetString
// refuses the text.
func ratParse(r *recorder, text string) {
	r.record(func() string {
		x, ok := new(big.Rat).SetString(text)
		if !ok {
			return "!"
		}
		return x.String()
	}, "rat.parse", text)
}

// decimal writes a number as a floating-point literal of some form.
func (r *recorder) decimal() string {
	mantissa := r.natOf(r.random.IntN(200))
	text := mantissa.String()
	switch r.random.IntN(5) {
	case 0:
		text = "0x" + mantissa.Text(16)
	case 1:
		text = "0b" + mantissa.Text(2)
	case 2:
		text = "0o" + mantissa.Text(8)
	}
	if at := r.random.IntN(len(text) + 4); at < len(text) && at > 1 {
		text = text[:at] + "." + text[at:]
	}
	exponent := r.random.IntN(700) - 350
	if r.random.IntN(8) == 0 {
		exponent = r.random.IntN(9000) - 4500
	}
	switch r.random.IntN(4) {
	case 0:
		text += "e" + fmt.Sprint(exponent)
	case 1:
		text += "p" + fmt.Sprint(exponent)
	case 2:
		text += pick(r, "e+", "E", "p+", "P") + fmt.Sprint(max(exponent, -exponent))
	}
	return pick(r, "", "", "-", "+") + text
}

// ratBinary records an operation on two fractions, such as `rat.add x y`.
func ratBinary(name string, apply func(z, x, y *big.Rat) *big.Rat) operation {
	return func(r *recorder) {
		x, y := r.rat(), r.rat()
		switch r.random.IntN(6) {
		case 0:
			y.Set(x)
		case 1:
			y.Neg(x)
		case 2:
			y.SetInt64(int64(r.random.IntN(3) - 1))
		}
		r.record(func() string { return apply(new(big.Rat), x, y).String() }, name, r.fraction(x), r.fraction(y))
	}
}

// ratUnary records an operation on one fraction, such as `rat.neg x`.
func ratUnary(name string, apply func(x *big.Rat) string) operation {
	return func(r *recorder) {
		x := r.rat()
		r.record(func() string { return apply(x) }, name, r.fraction(x))
	}
}

// toFloat records `rat.f32 x` or `rat.f64 x`: the bits of the float and
// whether it is exact.
func toFloat(name string, single bool) operation {
	return func(r *recorder) {
		x := r.beside(single)
		if r.random.IntN(4) == 0 {
			x = r.rat()
		}
		recordNearest(r, name, x, r.fraction(x))
	}
}

// recordNearest records `rat.f32 x` or `rat.f64 x` for x, which is
// written as the text.
func recordNearest(r *recorder, name string, x *big.Rat, text string) {
	r.record(func() string {
		if name == "rat.f32" {
			f, exact := x.Float32()
			return fmt.Sprintf("%08x %s", math.Float32bits(f), flag01(exact))
		}
		f, exact := x.Float64()
		return fmt.Sprintf("%016x %s", math.Float64bits(f), flag01(exact))
	}, name, text)
}

// ratReads records `rat.reads text`: whether SetString reads the text,
// for a text whose value is too long to write or to print.
func ratReads(r *recorder, text string) {
	r.record(func() string {
		_, ok := new(big.Rat).SetString(text)
		return flag01(ok)
	}, "rat.reads", text)
}

// recordFromFloat records `rat.fromf64 bits`: SetFloat64, or ! where it
// refuses the float.
func recordFromFloat(r *recorder, bits uint64) {
	r.record(func() string {
		x := new(big.Rat).SetFloat64(math.Float64frombits(bits))
		if x == nil {
			return "!"
		}
		return x.String()
	}, "rat.fromf64", strconv.FormatUint(bits, 16))
}

var ratOperations = []operation{
	func(r *recorder) { ratParse(r, r.edit(pick(r, ratTexts...))) },
	func(r *recorder) { ratParse(r, r.edit(r.decimal())) },
	func(r *recorder) { ratParse(r, r.decimal()) },
	func(r *recorder) { ratParse(r, r.edit(r.fraction(r.rat()))) },
	ratBinary("rat.add", (*big.Rat).Add),
	ratBinary("rat.sub", (*big.Rat).Sub),
	ratBinary("rat.mul", (*big.Rat).Mul),
	ratBinary("rat.quo", (*big.Rat).Quo),
	ratBinary("rat.cmp", func(z, x, y *big.Rat) *big.Rat { return z.SetInt64(int64(x.Cmp(y))) }),
	ratUnary("rat.neg", func(x *big.Rat) string { return new(big.Rat).Neg(x).String() }),
	ratUnary("rat.sqr", func(x *big.Rat) string { return new(big.Rat).Mul(x, x).String() }),
	ratUnary("rat.sign", func(x *big.Rat) string { return fmt.Sprint(x.Sign()) }),
	ratUnary("rat.parts", func(x *big.Rat) string { return fmt.Sprint(x.Num(), " ", x.Denom(), " ", flag01(x.IsInt())) }),
	toFloat("rat.f32", true),
	toFloat("rat.f64", false),
	toFloat("rat.f32", true),
	toFloat("rat.f64", false),
	// `rat.new a b`: NewRat.
	func(r *recorder) {
		a, b := int64(r.word()), int64(r.word())
		r.record(func() string { return big.NewRat(a, b).String() }, "rat.new", fmt.Sprint(a), fmt.Sprint(b))
	},
	// `rat.frac x y`: SetFrac.
	func(r *recorder) {
		x, y := r.pair()
		r.record(func() string { return new(big.Rat).SetFrac(x, y).String() }, "rat.frac", r.literal(x), r.literal(y))
	},
	// `rat.fromint x`: SetInt.
	func(r *recorder) {
		x := r.int()
		r.record(func() string { return new(big.Rat).SetInt(x).String() }, "rat.fromint", r.literal(x))
	},
	func(r *recorder) { recordFromFloat(r, r.float()) },
}

// fixed records the texts of the tables as they are, before any edit.
func fixed(r *recorder) {
	for _, text := range intTexts {
		intParse(r, text)
		ratParse(r, text)
	}
	for _, text := range append(ratTexts, ratLimits...) {
		ratParse(r, text)
	}
}
