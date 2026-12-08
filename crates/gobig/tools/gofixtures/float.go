package main

import (
	"fmt"
	"math"
	"math/big"
	"strconv"
)

// floatTexts are texts that Float.SetString reads or refuses for a
// reason of its own. The recorder also edits them. ratTexts are read
// as floats too.
var floatTexts = []string{
	"Inf", "inf", "+Inf", "-Inf", "+inf", "-inf", "INF", "Infinity", "++Inf", "Inf ", "NaN", "-0", "+0", "-0.0", "-0e5",
	"-0x0p9", "0e-9999999999", "1e-9999999999", "1e9999999999", "0x1p2147483646", "0x1p2147483647", "0x.8p2147483647",
	"0x1p-2147483649", "0x1p-2147483650", "0x.8p-2147483648", "1e646456992", "1e646456993", "1e-646456993",
	"1e-646457003", "12345678901234567890123456789012345678901234567890e-25", "1e27", "1e28", "1e-27", "1e-28", "5e55",
	"0.1", "0.3", "1e22", "1e23", "1e100", "1e-100", "1e308", "1e-324", "1e4096", "1e-4096", "0x1.8p1", "0b1.1p1",
	"0o1.4p1", "0x1e1", "1e+1", "1E-1", "0x1P+1", ".5e1", "5.e1", "1_0e1_0", "0x_1.8p0_1",
}

// precisions are the precisions an operation rounds to: those of
// go/constant, of the floats of a machine, and the ones around a word.
var precisions = []uint{1, 2, 3, 24, 53, 63, 64, 65, 127, 128, 129, 500, 508, 512, 512, 512, 512, 576, 640}

var modes = []big.RoundingMode{big.ToNearestEven, big.ToNearestEven, big.ToZero, big.AwayFromZero}

func modeName(mode big.RoundingMode) string {
	switch mode {
	case big.ToZero:
		return "zero"
	case big.AwayFromZero:
		return "away"
	}
	return "even"
}

func accuracy(acc big.Accuracy) string {
	return map[big.Accuracy]string{big.Below: "<", big.Exact: "=", big.Above: ">"}[acc]
}

// A target is the precision and the mode of a result.
type target struct {
	prec uint
	mode big.RoundingMode
}

func (r *recorder) target() target {
	prec := pick(r, precisions...)
	if r.random.IntN(5) == 0 {
		prec = uint(1 + r.random.IntN(700))
	}
	return target{prec, pick(r, modes...)}
}

func (t target) float() *big.Float {
	return new(big.Float).SetPrec(t.prec).SetMode(t.mode)
}

func (t target) operands() []string {
	return []string{fmt.Sprint(t.prec), modeName(t.mode)}
}

// exponent returns an exponent: mostly near zero, at times at the edge
// of the floats of a machine or of big.Float itself.
func (r *recorder) exponent() int {
	switch r.random.IntN(12) {
	case 0:
		return pick(r, -1074, -1022, -149, -126, 127, 128, 1023, 1024) + r.random.IntN(5) - 2
	case 1:
		return pick(r, big.MaxExp, big.MinExp, big.MaxExp/2, big.MinExp/2) + pick(r, -1, 1)*r.random.IntN(700)
	case 2, 3:
		return r.random.IntN(20000) - 10000
	default:
		return r.random.IntN(1400) - 700
	}
}

// floatOf returns a float of either sign with a mantissa of at most
// 700 bits, or at times a zero or an infinity.
func (r *recorder) floatOf() *big.Float {
	switch r.random.IntN(30) {
	case 0:
		return new(big.Float).SetInf(r.random.IntN(2) == 0)
	case 1:
		zero := new(big.Float)
		if r.random.IntN(2) == 0 {
			zero.Neg(zero)
		}
		return zero
	}
	mantissa := r.natOf(1 + r.random.IntN(pick(r, 8, 64, 130, 512, 700)))
	if r.random.IntN(2) == 0 {
		mantissa.Neg(mantissa)
	}
	x := new(big.Float).SetInt(mantissa)
	exponent := r.exponent()
	if r.random.IntN(3) == 0 {
		// An integer, or nearly one.
		exponent = x.MantExp(nil) + r.random.IntN(9) - 4
	}
	return x.SetMantExp(new(big.Float).SetMantExp(x, -x.MantExp(nil)), exponent)
}

// floatPair returns two floats. Often they are close, so that their sum
// or their difference rounds or cancels, or far apart.
func (r *recorder) floatPair() (*big.Float, *big.Float) {
	x, y := r.floatOf(), r.floatOf()
	switch r.random.IntN(8) {
	case 0:
		y.Copy(x)
	case 1:
		y.Neg(x)
	case 2, 3:
		if !x.IsInf() && !y.IsInf() && x.Sign() != 0 && y.Sign() != 0 {
			gap := r.random.IntN(pick(r, 3, 70, 600, 2000)) - 1
			y.SetMantExp(new(big.Float).SetMantExp(y, -y.MantExp(nil)), x.MantExp(nil)-gap)
		}
	case 4:
		// Next to x: one unit in a low place away.
		if !x.IsInf() && x.Sign() != 0 {
			unit := new(big.Float).SetMantExp(big.NewFloat(1), x.MantExp(nil)-r.random.IntN(700))
			y = new(big.Float).SetPrec(2000).Add(x, unit)
			if r.random.IntN(2) == 0 {
				y.Neg(y)
			}
		}
	}
	return x, y
}

func exact(x *big.Float) string {
	return x.Text('p', 0)
}

// floatParse records `float.parse prec mode text`: the float, or ! where
// SetString refuses the text.
func floatParse(r *recorder, t target, text string) {
	r.record(func() string {
		x, ok := t.float().SetString(text)
		if !ok {
			return "!"
		}
		return exact(x)
	}, "float.parse", append(t.operands(), text)...)
}

// floatBinary records an operation on two floats, such as
// `float.add prec mode x y`.
func floatBinary(name string, apply func(z, x, y *big.Float) *big.Float) operation {
	return func(r *recorder) {
		x, y := r.floatPair()
		t := r.target()
		r.record(func() string { return exact(apply(t.float(), x, y)) }, name, append(t.operands(), exact(x), exact(y))...)
	}
}

// floatUnary records an operation on one float, such as `float.f64 x`.
func floatUnary(name string, apply func(x *big.Float) string) operation {
	return func(r *recorder) {
		x := r.floatOf()
		r.record(func() string { return apply(x) }, name, exact(x))
	}
}

// besideFloat returns a float at or beside a float of a machine, where
// rounding to one decides.
func (r *recorder) besideFloat(single bool) *big.Float {
	x := new(big.Float).SetPrec(1400)
	x.SetRat(r.beside(single))
	return x
}

func floatBits(name string, single bool) operation {
	return func(r *recorder) {
		x := r.besideFloat(single)
		if r.random.IntN(3) == 0 {
			x = r.floatOf()
		}
		recordFloatBits(r, name, single, x)
	}
}

// recordFloatBits records `float.f32 x` or `float.f64 x`: the bits of
// the nearest float of that size and the accuracy.
func recordFloatBits(r *recorder, name string, single bool, x *big.Float) {
	r.record(func() string {
		if single {
			f, acc := x.Float32()
			return fmt.Sprintf("%08x %s", math.Float32bits(f), accuracy(acc))
		}
		f, acc := x.Float64()
		return fmt.Sprintf("%016x %s", math.Float64bits(f), accuracy(acc))
	}, name, exact(x))
}

var floatOperations = []operation{
	func(r *recorder) { floatParse(r, r.target(), r.edit(pick(r, append(floatTexts, ratTexts...)...))) },
	func(r *recorder) { floatParse(r, r.target(), r.edit(r.decimal())) },
	func(r *recorder) { floatParse(r, r.target(), r.decimal()) },
	func(r *recorder) { floatParse(r, target{512, big.ToNearestEven}, r.decimal()) },
	floatBinary("float.add", (*big.Float).Add),
	floatBinary("float.sub", (*big.Float).Sub),
	floatBinary("float.mul", (*big.Float).Mul),
	floatBinary("float.quo", (*big.Float).Quo),
	floatBinary("float.add", (*big.Float).Add),
	floatBinary("float.sub", (*big.Float).Sub),
	// `float.cmp x y`.
	func(r *recorder) {
		x, y := r.floatPair()
		r.record(func() string { return fmt.Sprint(x.Cmp(y)) }, "float.cmp", exact(x), exact(y))
	},
	// `float.round prec mode x`: Set.
	func(r *recorder) {
		x, t := r.floatOf(), r.target()
		r.record(func() string { return exact(t.float().Set(x)) }, "float.round", append(t.operands(), exact(x))...)
	},
	floatUnary("float.neg", func(x *big.Float) string { return exact(new(big.Float).Neg(x)) }),
	// `float.info x`: Sign, Signbit, IsInf, IsInt and both results of
	// MantExp.
	floatUnary("float.info", func(x *big.Float) string {
		mantissa := new(big.Float)
		exponent := x.MantExp(mantissa)
		return fmt.Sprint(x.Sign(), flag01(x.Signbit()), flag01(x.IsInf()), flag01(x.IsInt()), " ", exponent, " ", exact(mantissa))
	}),
	// `float.int x`: Int and its accuracy, or ! for an infinity.
	func(r *recorder) {
		x := r.floatOf()
		if exponent := x.MantExp(nil); exponent > 100000 || exponent < -100000 {
			// An integer of gigabytes.
			x.SetMantExp(new(big.Float).SetMantExp(x, -exponent), exponent%100000)
		}
		r.record(func() string {
			whole, acc := x.Int(nil)
			if whole == nil {
				return "!"
			}
			return whole.String() + " " + accuracy(acc)
		}, "float.int", exact(x))
	},
	// `float.rat x`: Rat, or ! for an infinity.
	func(r *recorder) {
		x := r.floatOf()
		if exponent := x.MantExp(nil); exponent > 100000 || exponent < -100000 {
			x.SetMantExp(new(big.Float).SetMantExp(x, -exponent), exponent%100000)
		}
		r.record(func() string {
			fraction, _ := x.Rat(nil)
			if fraction == nil {
				return "!"
			}
			return fraction.String()
		}, "float.rat", exact(x))
	},
	floatBits("float.f32", true),
	floatBits("float.f64", false),
	floatBits("float.f32", true),
	floatBits("float.f64", false),
	// `float.fromint prec mode x`: SetInt.
	func(r *recorder) {
		x, t := r.int(), r.target()
		r.record(func() string { return exact(t.float().SetInt(x)) }, "float.fromint", append(t.operands(), r.literal(x))...)
	},
	// `float.fromrat prec mode x`: SetRat.
	func(r *recorder) {
		x, t := r.rat(), r.target()
		r.record(func() string { return exact(t.float().SetRat(x)) }, "float.fromrat", append(t.operands(), r.fraction(x))...)
	},
	func(r *recorder) { recordFloatFromFloat(r, r.float()) },
	// `float.fromi64 x`: SetInt64 into a float of 64 bits.
	func(r *recorder) {
		x := int64(r.word())
		if r.random.IntN(2) == 0 {
			x = -x
		}
		r.record(func() string { return exact(new(big.Float).SetInt64(x)) }, "float.fromi64", fmt.Sprint(x))
	},
}

// recordFloatFromFloat records `float.fromf64 bits`: SetFloat64 into a
// float of 53 bits, which panics for what is not a number.
func recordFloatFromFloat(r *recorder, bits uint64) {
	r.record(func() string {
		return exact(new(big.Float).SetFloat64(math.Float64frombits(bits)))
	}, "float.fromf64", strconv.FormatUint(bits, 16))
}

// fixedFloats records the texts of the tables as they are, before any
// edit, at the precision of go/constant.
func fixedFloats(r *recorder) {
	texts := append(append(append([]string{}, floatTexts...), ratTexts...), ratLimits...)
	for _, text := range append(texts, intTexts...) {
		floatParse(r, target{512, big.ToNearestEven}, text)
	}
}
