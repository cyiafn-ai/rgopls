package main

import (
	"fmt"
	"math"
	"math/big"
	"strings"
)

// pick returns one of the choices.
func pick[T any](r *recorder, choices ...T) T {
	return choices[r.random.IntN(len(choices))]
}

// ints are integer literals at the places where the form of a value
// changes: the ends of the 64-bit integers, and the 4,096 bits above
// which a fraction becomes a float.
var ints = []string{
	"0", "1", "2", "3", "7", "10", "63", "64", "65", "255", "0x7fffffffffffffff", "0x8000000000000000",
	"0xffffffffffffffff", "0x10000000000000000", "9223372036854775807", "9223372036854775808",
	"18446744073709551615", "18446744073709551616", "0b101", "0o17", "017", "1_000", "0x_ff", "08", "0x", "",
	"1__0", "_1", "1_", "0b2", "-1", "+1", "1.0", "1e3", " 1", "1 ", "0X1F", "0B11", "0O7", "00", "0_0",
	"123456789012345678901234567890123456789012345678901234567890",
	"0x1" + strings.Repeat("0", 1023), "0x1" + strings.Repeat("0", 1024), "0x" + strings.Repeat("f", 1024),
	"0x" + strings.Repeat("f", 1023),
}

// floats are float literals of every base and at every limit: those of
// the floats of a machine, the 4,096 bits of a fraction, and the
// exponents that math/big ends at.
var floats = []string{
	"0.0", "0.", ".0", "1.", ".5", "0.1", "0.3", "1.5", "2.5", "1e0", "1e1", "1e10", "1e-10", "1E+2", "0e9", "123.456e7",
	"3.14159265358979323846264338327950288419716939937510582097494459",
	"2.71828182845904523536028747135266249775724709369995957496696763",
	"1e22", "1e23", "1e38", "3.4028235e38", "3.4028236e38", "1e39", "1e-45", "1.4e-45", "7e-46", "1e-46",
	"1.7976931348623157e308", "1.7976931348623159e308", "1e308", "1e309", "5e-324", "4.9e-324", "2.4e-324", "2.5e-324",
	"1e-325", "1e400", "1e-400", "0x1p0", "0x1p-1", "0x1.8p1", "0x.8p1", "0X1P+2", "0x1p1023", "0x1p1024", "0x1p-1074",
	"0x1p-1075", "0x1.fffffffffffffp1023", "0x1.fffffffffffff8p1023", "0x1p4094", "0x1p4095", "0x1p4096", "0x1p4097",
	"0x1p-4094", "0x1p-4095", "0x1p-4096", "0x1p-4097", "1e1232", "1e1233", "1e1234", "1e-1232", "1e-1233", "1e-1234",
	"1e4000", "1e-4000", "1e100000", "1e-100000", "6e-1886451601", "1e646456992", "1e646456993", "1e-646456993",
	"0x1p2147483646", "0x1p2147483647", "0x1p-2147483648", "0x1p-2147483649", "0x.8p-2147483648", "0x1p-2147483650",
	"0b1p3", "0o7p2", "0b1.1p0", "017.5", "09.5", "1_0.2_5", "1__0.5", "1e", "e1", ".", "1e+", "0x1p", "0x1.8", "0x1e3",
	"1.2.3", "1e1.5", "Inf", "inf", "+Inf", "NaN", "-1.5", "+1.5", "1", "100", "0x10", "1p3", "0", "00", "0e0",
	"0.00000000000000000000000000000000000000000000000000000000000000000000000000000000001",
	"123456789012345678901234567890123456789012345678901234567890.5",
}

// chars are rune literals, and what MakeFromLiteral makes of a text that
// is not one: it reads the first character or escape between the ends
// and ignores the rest.
var chars = []string{
	"'a'", "' '", "'0'", `'\n'`, `'\t'`, `'\\'`, `'\''`, `'\"'`, `'\a'`, `'\b'`, `'\f'`, `'\r'`, `'\v'`, `'\0'`, `'\000'`,
	`'\377'`, `'\400'`, `'\08'`, `'\x41'`, `'\xff'`, `'\xF'`, `'é'`, `'\u12'`, `'\ud800'`, `'\udfff'`, `''`,
	`'\U0001F600'`, `'\U00110000'`, `'\U0010ffff'`, `'\q'`, `'\'`, "'é'", "'日'", "'😀'", "'ab'", "''", "'", "", "a",
	"'\xff'", "'\xc3'", "'\xe6\x97'", "'a", "a'", `"a"`, "`a`", "'\n'", `'''`, `'\x4'`, `'éz'`, `'\`,
}

// strs are string literals, and texts that are not.
var strs = []string{
	`""`, "``", `"a"`, "`a`", `"hello, world"`, "`raw\\n`", `"\n\t\\\"\a\b\f\r\v"`, `"\'"`, `"\x41\xff"`, `"\377\000"`,
	`"é\U0001F600"`, `"\ud800"`, `"\q"`, `"\x4"`, `"\400"`, `"`, `"a`, `a"`, "`a", "a", "", `"a"b"`, "`a`b`", `'a'`,
	"\"é日😀\"", "\"\xff\"", "`\xff`", "`a\r\nb`", "\"a\nb\"", "`a\nb`", `"` + strings.Repeat("0123456789", 8) + `"`,
	"`" + strings.Repeat("é", 40) + "`", `"` + strings.Repeat("a", 71) + `"`, `"` + strings.Repeat("a", 72) + `"`,
	`"` + strings.Repeat("a", 73) + `"`, `"` + strings.Repeat("a", 70) + `é"`, `"` + strings.Repeat("a", 71) + `é"`,
	`"` + strings.Repeat(`\n`, 40) + `"`, `"` + strings.Repeat("a", 69) + `\"\""`,
}

// edit returns a text with a few of its bytes changed, which is how the
// recorder reaches what a reader of literals refuses.
func (r *recorder) edit(text string) string {
	bytes := []byte(text)
	for range 1 + r.random.IntN(2) {
		at := r.random.IntN(len(bytes) + 1)
		extra := "0123456789abcdefxXpPeE_.+-i'\"`\\ \xff\xc3"
		switch r.random.IntN(3) {
		case 0:
			bytes = append(bytes[:at:at], append([]byte{extra[r.random.IntN(len(extra))]}, bytes[at:]...)...)
		case 1:
			if at < len(bytes) {
				bytes = append(bytes[:at:at], bytes[at+1:]...)
			}
		default:
			if at < len(bytes) {
				bytes[at] = extra[r.random.IntN(len(extra))]
			}
		}
	}
	return string(bytes)
}

// integer returns a number of up to the bits given, of either sign,
// that is often a run of ones or one bit from a power of two.
func (r *recorder) integer(bits int) *big.Int {
	x := new(big.Int)
	size := r.random.IntN(bits + 1)
	if r.random.IntN(3) == 0 {
		size = pick(r, 62, 63, 64, 65, 127, 128, 511, 512, 513, 4095, 4096, 4097)
		size = min(size, bits)
	}
	switch r.random.IntN(4) {
	case 0:
		x.Lsh(big.NewInt(1), uint(size))
		x.Add(x, big.NewInt(int64(r.random.IntN(3)-1)))
	case 1:
		for i := 0; i < size; i += 32 {
			x.Lsh(x, 32).Or(x, big.NewInt(int64(r.random.Uint32())))
		}
	default:
		for done := 0; done < size; {
			run := min(1+r.random.IntN(pick(r, 4, 64, 200)), size-done)
			x.Lsh(x, uint(run))
			if r.random.IntN(2) == 0 {
				x.Or(x, new(big.Int).Sub(new(big.Int).Lsh(big.NewInt(1), uint(run)), big.NewInt(1)))
			}
			done += run
		}
	}
	if r.random.IntN(2) == 0 {
		x.Neg(x)
	}
	return x
}

// literal writes a number that is not negative as an integer literal
// of some base.
func (r *recorder) literal(x *big.Int) string {
	x = new(big.Int).Abs(x)
	switch r.random.IntN(5) {
	case 0:
		return "0x" + x.Text(16)
	case 1:
		return "0b" + x.Text(2)
	case 2:
		return "0o" + x.Text(8)
	}
	return x.String()
}

// decimal returns a float literal made up of random parts.
func (r *recorder) decimal() string {
	digits := func(most int) string {
		var out strings.Builder
		for range r.random.IntN(most + 1) {
			out.WriteByte(byte('0' + r.random.IntN(10)))
		}
		return out.String()
	}
	text := digits(25) + "." + digits(25)
	if text == "." {
		text = "0."
	}
	if r.random.IntN(2) == 0 {
		text += "e" + pick(r, "", "+", "-") + fmt.Sprint(r.random.IntN(pick(r, 5, 40, 320, 1300, 5000)))
	}
	return text
}

// leaf returns a word that makes a value.
func (r *recorder) leaf() string {
	edited := func(texts []string) string {
		text := pick(r, texts...)
		if r.random.IntN(4) == 0 {
			text = r.edit(text)
		}
		return escape(text)
	}
	switch r.random.IntN(24) {
	case 0, 1:
		return "int:" + edited(ints)
	case 2, 3, 4:
		return "int:" + r.literal(r.integer(pick(r, 64, 64, 200, r.bits)))
	case 5, 6:
		return "float:" + edited(floats)
	case 7, 8:
		return "float:" + escape(r.decimal())
	case 9:
		return "imag:" + edited(floats) + "i"
	case 10:
		return "imag:" + escape(pick(r, "0i", "1i", "0123i", "0x10i", "1e3i", "i", "1", "0b11i", "1.5i", "09i", "0o7i", "1ii", r.decimal()+"i"))
	case 11:
		return "char:" + edited(chars)
	case 12, 13:
		return "string:" + edited(strs)
	case 14:
		return "str:" + escape(pick(r, "", "a", "b", "ab", "é", "\xff", "a b", "%", strings.Repeat("xy", 40)))
	case 15:
		return "bool:" + pick(r, "0", "1")
	case 16:
		return "i64:" + fmt.Sprint(pick(r, 0, 1, -1, 2, -2, 63, 64, math.MaxInt64, math.MinInt64, math.MinInt64+1, int(r.random.Int64()), -r.random.IntN(1000)))
	case 17:
		return "u64:" + fmt.Sprint(pick(r, 0, 1, math.MaxInt64, math.MaxInt64+1, math.MaxUint64, r.random.Uint64()))
	case 18, 19:
		bits := pick(r, 0, 1<<63, 1, 1<<63|1, 0x7ff0000000000000, 0xfff0000000000000, 0x7ff8000000000001, 0x7fefffffffffffff,
			0x0010000000000000, 0x000fffffffffffff, 0x3ff0000000000000, 0x3fb999999999999a, 0x4340000000000000,
			0x43e0000000000000, 0x43f0000000000000, r.random.Uint64(), r.random.Uint64())
		return fmt.Sprintf("f64:%x", bits)
	case 20:
		return "bytes:" + pick(r, "", "00", "01", "0001", "0100", "ffffffffffffff7f", "0000000000000080", "ffffffffffffffff",
			"000000000000000001", "0102030405060708090a0b0c0d0e0f1011", "010000", fmt.Sprintf("%x", r.integer(200).Bytes()))
	case 21:
		return "bigint:" + r.integer(pick(r, 64, 200, r.bits)).String()
	case 22:
		denom := new(big.Int).Abs(r.integer(pick(r, 8, 64, 200, r.bits)))
		if denom.Sign() == 0 {
			denom.SetInt64(1)
		}
		return "bigrat:" + new(big.Rat).SetFrac(r.integer(pick(r, 8, 64, 200, r.bits)), denom).String()
	default:
		if r.random.IntN(8) == 0 {
			return "unknown"
		}
		text := pick(r, "0", "-0", "1", "-1.5", "0.1", "1e100", "1e-100", "1e5000", "-1e-5000", "Inf", "-Inf", "0x1p4095",
			"0x1p4096", "0x1p-4096", "0x1p-4097", "0x.8p-2147483648", "0x.ffffffffffffffffp-2147483648", r.decimal())
		return fmt.Sprintf("bigfloat:%d:%s", pick(r, 1, 24, 53, 64, 512, 1000), text)
	}
}

// The operators of each operation, and with them a few tokens that are
// not operators of it.
var (
	unaries   = []string{"+", "-", "!", "^", "^", "*", "&"}
	binaries  = []string{"+", "-", "*", "/", "/=", "%", "&", "|", "^", "&^", "&&", "||", "+", "-", "*", "/", "==", "<<"}
	compares  = []string{"==", "!=", "<", "<=", ">", ">=", "+"}
	shifts    = []string{"<<", ">>", "<<", ">>", "+"}
	functions = []string{"ToInt", "ToFloat", "ToComplex", "Real", "Imag", "Num", "Denom", "MakeImag"}
)

// operation returns a word for an operation on one value, and whether
// it takes a second.
func (r *recorder) operation() (word string, two bool) {
	switch r.random.IntN(10) {
	case 0:
		return fmt.Sprintf("unary:%s:%d", pick(r, unaries...), pick(r, 0, 0, 0, 1, 8, 16, 64, 65, 200)), false
	case 1, 2:
		return "call:" + pick(r, functions...), false
	case 3:
		count := pick(r, 0, 1, 2, 63, 64, 65, r.random.IntN(130), r.random.IntN(r.bits/4+1))
		return fmt.Sprintf("shift:%s:%d", pick(r, shifts...), count), false
	case 4, 5:
		return "compare:" + pick(r, compares...), true
	default:
		return "binary:" + pick(r, binaries...), true
	}
}

// program returns a program of the depth given: a value, or an
// operation on programs one less deep.
func (r *recorder) program(depth int) []string {
	if depth == 0 {
		return []string{r.leaf()}
	}
	word, two := r.operation()
	program := r.program(depth - 1)
	if two {
		other := r.program(depth - 1)
		if r.random.IntN(8) == 0 {
			// One value on both sides, which is a path of its own
			// where a number is multiplied by itself.
			other = []string{"dup"}
		}
		program = append(program, other...)
	}
	return append(program, word)
}

// grid are values of every form, which fixed combines with one another
// under every operator. The gate takes the first gateGrid of them,
// which has one of each form and the zeros.
var grid = []string{
	"unknown", "bool:1", "bool:0", "str:a", "i64:0", "i64:7", "i64:-9223372036854775808", "int:9223372036854775808",
	"float:0.5", "float:1e1233", "float:1e5000", "float:1e-5000", "imag:1i", "imag:1e5000i",
	"str:", "str:b", "i64:1", "i64:-1", "i64:9223372036854775807", "int:0x10000000000000000",
	"bigint:-9223372036854775809", "float:-1.5", "float:1e100", "float:1e-100", "float:1e-1233", "imag:0.5i",
	"float:1e1000000", "imag:0i",
}

const gateGrid = 14

// fixed records what does not depend on the random numbers: every
// literal of the tables, every function and operator on every value of
// the grid, and every operator on every pair of them.
func fixed(r *recorder, grid []string) {
	tables := []struct {
		kind  string
		texts []string
	}{{"int", ints}, {"float", floats}, {"char", chars}, {"string", strs}}
	for _, table := range tables {
		for _, text := range table.texts {
			r.record(all, table.kind+":"+escape(text))
		}
	}
	for _, text := range floats {
		r.record(all, "imag:"+escape(text)+"i")
		r.record(all, "float:"+escape("-"+text), "unary:-:0")
	}
	r.record(brief, "ident:a")
	// ToInt takes a float for an integer where rounding it to 508 bits,
	// down or up, gives one: numbers of 507 to 509 bits and a half, and
	// one just below 1.
	for _, text := range []string{
		"0x1" + strings.Repeat("0", 126) + "1.8p0", "0x8" + strings.Repeat("0", 125) + "1.8p0",
		"0x2" + strings.Repeat("0", 126) + "1.8p0", "-0x1" + strings.Repeat("0", 126) + "1.8p0",
		"0x1" + strings.Repeat("0", 126) + "3.8p0", "0x." + strings.Repeat("f", 150) + "p0",
		"-0x." + strings.Repeat("f", 150) + "p0", "0x." + strings.Repeat("f", 127) + "p0", "0x1.8p0", "0x1.8p600",
	} {
		r.record(all, "bigfloat:700:"+text, "call:ToInt")
		r.record(brief, "bigfloat:700:"+text, "call:ToComplex", "call:ToInt")
	}
	// A float that Make was given with more than 512 bits is rounded
	// to them by the first operation on it, a negation too.
	for _, word := range []string{"unary:-:0", "unary:+:0", "call:ToFloat", "call:ToInt", "call:ToComplex", "dup binary:*", "dup binary:-"} {
		for _, x := range []string{"bigfloat:1000:0.1", "bigfloat:1000:-1e-5000", "bigfloat:1000:1e5000", "bigfloat:600:0x1.000000001p4096"} {
			r.record(all, append([]string{x}, strings.Fields(word)...)...)
		}
	}
	for _, x := range grid {
		r.record(all, x)
		for _, function := range functions {
			r.record(all, x, "call:"+function)
		}
		for _, op := range unaries {
			for _, prec := range []int{0, 8, 64, 65} {
				r.record(brief, x, fmt.Sprintf("unary:%s:%d", op, prec))
			}
		}
		for _, op := range shifts {
			for _, count := range []int{0, 1, 63, 64, 65, 200} {
				r.record(brief, x, fmt.Sprintf("shift:%s:%d", op, count))
			}
		}
		for _, y := range grid {
			for _, op := range binaries[:13] {
				r.record(brief, x, y, "binary:"+op)
			}
			for _, op := range compares {
				r.record(brief, x, y, "compare:"+op)
			}
		}
	}
}
