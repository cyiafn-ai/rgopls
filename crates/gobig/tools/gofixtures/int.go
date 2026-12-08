package main

import (
	"fmt"
	"math/big"
	"strconv"
	"strings"
)

// intTexts are texts that SetString reads or refuses for a reason of
// its own. The recorder also edits them.
var intTexts = []string{
	"", "0", "-0", "+0", "1", "-1", "+1", "00", "07", "08", "0_7", "0_", "_0", "0__7", "1_000", "1__000", "_1", "1_",
	"0x", "0X1f", "0x_1f", "0x1_f", "0x1f_", "0x_", "0b", "0b101", "0B1_01", "0b2", "0o", "0o17", "0O17", "0o8",
	"0o_7", "+0x10", "-0b11", "--1", "+-1", "1.0", "1e3", "0x1p3", " 1", "1 ", "a", "0a", "0xg", "18446744073709551615",
	"18446744073709551616", "-9223372036854775808", "9223372036854775807", "0xffffffffffffffff", "0x10000000000000000",
	"0b1111111111111111111111111111111111111111111111111111111111111111",
	"0b10000000000000000000000000000000000000000000000000000000000000000",
	"0o1777777777777777777777", "0o2000000000000000000000", "0777777777777777777777", "01000000000000000000000",
	"340282366920938463463374607431768211455", "340282366920938463463374607431768211456",
	"10000000000000000000", "9999999999999999999", "100000000000000000000000000000000000000",
	"0x0", "0b0", "0o0", "000", "0_0", "0x00000000000000000000000000000001", "1__", "0x__1", "٣",
}

func show(x *big.Int) string {
	return x.String()
}

func flag01(ok bool) string {
	if ok {
		return "1"
	}
	return "0"
}

// intParse records `int.parse text`: the value, or ! where SetString
// refuses the text.
func intParse(r *recorder, text string) {
	r.record(func() string {
		x, ok := new(big.Int).SetString(text, 0)
		if !ok {
			return "!"
		}
		return show(x)
	}, "int.parse", text)
}

// An intBinary is an operation on two integers, such as int.add.
type intBinary struct {
	name  string
	apply func(z, x, y *big.Int) *big.Int
}

var intBinaries = []intBinary{
	{"int.add", (*big.Int).Add},
	{"int.sub", (*big.Int).Sub},
	{"int.mul", (*big.Int).Mul},
	{"int.quo", (*big.Int).Quo},
	{"int.rem", (*big.Int).Rem},
	{"int.and", (*big.Int).And},
	{"int.andnot", (*big.Int).AndNot},
	{"int.or", (*big.Int).Or},
	{"int.xor", (*big.Int).Xor},
	{"int.cmp", func(z, x, y *big.Int) *big.Int { return z.SetInt64(int64(x.Cmp(y))) }},
}

// record writes the answer for x and y, which are written as the texts.
func (b intBinary) record(r *recorder, x, y *big.Int, texts ...string) {
	r.record(func() string { return show(b.apply(new(big.Int), x, y)) }, b.name, texts...)
}

// random records the operation on two numbers of the recorder.
func (b intBinary) random(r *recorder) {
	x, y := r.pair()
	b.record(r, x, y, r.literal(x), r.literal(y))
}

// An intUnary is an operation on one integer, such as int.neg.
type intUnary struct {
	name  string
	apply func(x *big.Int) string
}

var intUnaries = []intUnary{
	{"int.neg", func(x *big.Int) string { return show(new(big.Int).Neg(x)) }},
	{"int.not", func(x *big.Int) string { return show(new(big.Int).Not(x)) }},
	// A number times itself is a path of its own in Go, and in the port.
	{"int.sqr", func(x *big.Int) string { return show(new(big.Int).Mul(x, x)) }},
	{"int.sign", func(x *big.Int) string { return fmt.Sprint(x.Sign()) }},
	{"int.bitlen", func(x *big.Int) string { return fmt.Sprint(x.BitLen()) }},
	{"int.i64", func(x *big.Int) string { return fmt.Sprint(flag01(x.IsInt64()), " ", x.Int64()) }},
	{"int.u64", func(x *big.Int) string { return fmt.Sprint(flag01(x.IsUint64()), " ", x.Uint64()) }},
	{"int.words", func(x *big.Int) string {
		var words []string
		for _, word := range x.Bits() {
			words = append(words, strconv.FormatUint(uint64(word), 16))
		}
		return strings.Join(words, ",")
	}},
}

// random records the operation on a number of the recorder.
func (u intUnary) random(r *recorder) {
	x := r.int()
	if r.random.IntN(3) == 0 {
		// At the boundaries of the 64-bit integers.
		x.SetUint64(r.word())
		x.Add(x, big.NewInt(int64(r.random.IntN(3)-1)))
		if r.random.IntN(2) == 0 {
			x.Neg(x)
		}
	}
	r.record(func() string { return u.apply(x) }, u.name, r.literal(x))
}

// shift records `int.shl x n` or `int.shr x n`.
func shift(name string, apply func(z, x *big.Int, n uint) *big.Int) operation {
	return func(r *recorder) {
		x := r.int()
		n := uint(r.random.IntN(200))
		if r.random.IntN(3) == 0 {
			n = uint(64*r.random.IntN(5) + r.random.IntN(3))
		}
		r.record(func() string { return show(apply(new(big.Int), x, n)) }, name, r.literal(x), fmt.Sprint(n))
	}
}

var intOperations = []operation{
	func(r *recorder) { intParse(r, r.edit(pick(r, intTexts...))) },
	func(r *recorder) { intParse(r, r.edit(r.literal(r.int()))) },
	func(r *recorder) { intParse(r, r.literal(r.int())) },
	// Division twice as often as the rest.
	intBinaries[3].random,
	intBinaries[4].random,
	shift("int.shl", (*big.Int).Lsh),
	shift("int.shr", (*big.Int).Rsh),
	// `int.fromwords w,w,w`: SetBits of the words, which may have zeros
	// at the top.
	func(r *recorder) {
		var words []big.Word
		var texts []string
		for range r.random.IntN(5) {
			word := r.word() * uint64(r.random.IntN(3)/2+r.random.IntN(2))
			words = append(words, big.Word(word))
			texts = append(texts, strconv.FormatUint(word, 16))
		}
		r.record(func() string { return show(new(big.Int).SetBits(words)) }, "int.fromwords", strings.Join(texts, ","))
	},
	func(r *recorder) {
		x := int64(r.word())
		r.record(func() string { return show(big.NewInt(x)) }, "int.fromi64", fmt.Sprint(x))
	},
	func(r *recorder) {
		x := r.word()
		r.record(func() string { return show(new(big.Int).SetUint64(x)) }, "int.fromu64", fmt.Sprint(x))
	},
}

func init() {
	for _, binary := range intBinaries {
		intOperations = append(intOperations, binary.random)
	}
	for _, unary := range intUnaries {
		intOperations = append(intOperations, unary.random)
	}
}
