// Command gofixtures records what go/constant answers for many small
// programs, one tab-separated record per line, for the tests in
// src/tests to compare with.
//
//	cd crates/goconstant/tools/gofixtures
//	GOTOOLCHAIN=go1.27.0 go run . -n 300000 > /tmp/goconstant.tsv
//	GOCONSTANT_FIXTURES=/tmp/goconstant.tsv cargo test --release -p goconstant recorded
//
// A record is what is observed and a program, a tab, and Go's answer,
// each quoted by strconv.Quote. An answer longer than 64 bytes is
// recorded as # with its FNV-1a hash, a space and its length.
//
// A program is words with a space between two, run on a stack: a word
// makes a value (int:0x10 is the literal 0x10) or takes the values on
// top and puts a result there (binary:+), and dup puts the value on top
// there once more. run in this file has every word. What is observed of the result is one of the words of observe.go:
// value, string, nums, misc.
//
//	GOTOOLCHAIN=go1.27.0 go run . -gate > ../../src/tests/recorded.tsv
//
// records the smaller file that the gate compares with.
package main

import (
	"bufio"
	"encoding/hex"
	"flag"
	"fmt"
	"go/constant"
	"go/token"
	"hash/fnv"
	"math"
	"math/big"
	"math/rand/v2"
	"os"
	"strconv"
	"strings"
)

// A recorder writes records and makes the programs of them.
type recorder struct {
	out    *bufio.Writer
	random *rand.Rand
	// bits is the size of the largest numbers that a program starts from.
	bits int
}

// longest is the length of the longest answer that is recorded as it is.
const longest = 64

// shorten returns a long answer as its FNV-1a hash and its length, so
// that the records stay small.
func shorten(text string) string {
	if len(text) <= longest {
		return text
	}
	hash := fnv.New64a()
	hash.Write([]byte(text))
	return fmt.Sprintf("#%016x %d", hash.Sum64(), len(text))
}

// escape writes bytes as one word of a program: a byte that is not a
// visible ASCII character, and the percent sign, as % and two
// hexadecimal digits.
func escape(text string) string {
	var out strings.Builder
	for i := 0; i < len(text); i++ {
		if c := text[i]; c <= ' ' || c >= 0x7f || c == '%' {
			fmt.Fprintf(&out, "%%%02x", c)
		} else {
			out.WriteByte(c)
		}
	}
	return out.String()
}

// unescape undoes escape.
func unescape(word string) string {
	var out []byte
	for i := 0; i < len(word); i++ {
		if word[i] == '%' {
			value, err := strconv.ParseUint(word[i+1:i+3], 16, 8)
			if err != nil {
				panic(err)
			}
			out = append(out, byte(value))
			i += 2
		} else {
			out = append(out, word[i])
		}
	}
	return string(out)
}

// tokens maps the text of a token to the token.
var tokens = func() map[string]token.Token {
	all := map[string]token.Token{}
	for t := token.ILLEGAL; t <= token.TILDE; t++ {
		all[t.String()] = t
	}
	return all
}()

// literals are the words that make a value from a Go literal.
var literals = map[string]token.Token{
	"int": token.INT, "float": token.FLOAT, "imag": token.IMAG, "char": token.CHAR, "string": token.STRING,
	// Not the token of a literal: MakeFromLiteral panics.
	"ident": token.IDENT,
}

// calls are the functions of one value.
var calls = map[string]func(constant.Value) constant.Value{
	"ToInt": constant.ToInt, "ToFloat": constant.ToFloat, "ToComplex": constant.ToComplex,
	"Real": constant.Real, "Imag": constant.Imag, "Num": constant.Num, "Denom": constant.Denom,
	"MakeImag": constant.MakeImag,
}

func number(text string) uint64 {
	n, err := strconv.ParseUint(text, 10, 64)
	if err != nil {
		panic(err)
	}
	return n
}

// made returns the value that a word other than an operation makes.
func made(name, rest string) constant.Value {
	if kind, ok := literals[name]; ok {
		return constant.MakeFromLiteral(unescape(rest), kind, 0)
	}
	switch name {
	case "unknown":
		return constant.MakeUnknown()
	case "bool":
		return constant.MakeBool(rest == "1")
	case "str":
		return constant.MakeString(unescape(rest))
	case "i64":
		n, err := strconv.ParseInt(rest, 10, 64)
		if err != nil {
			panic(err)
		}
		return constant.MakeInt64(n)
	case "u64":
		return constant.MakeUint64(number(rest))
	case "f64":
		bits, err := strconv.ParseUint(rest, 16, 64)
		if err != nil {
			panic(err)
		}
		return constant.MakeFloat64(math.Float64frombits(bits))
	case "bytes":
		bytes, err := hex.DecodeString(rest)
		if err != nil {
			panic(err)
		}
		return constant.MakeFromBytes(bytes)
	case "bigint":
		x, _ := new(big.Int).SetString(rest, 0)
		return constant.Make(x)
	case "bigrat":
		x, _ := new(big.Rat).SetString(rest)
		return constant.Make(x)
	case "bigfloat":
		prec, text, _ := strings.Cut(rest, ":")
		x, _ := new(big.Float).SetPrec(uint(number(prec))).SetString(text)
		return constant.Make(x)
	}
	panic("no word " + name)
}

// run runs a program and returns the value left on its stack.
func run(program []string) constant.Value {
	var stack []constant.Value
	pop := func() constant.Value {
		top := stack[len(stack)-1]
		stack = stack[:len(stack)-1]
		return top
	}
	for _, word := range program {
		name, rest, _ := strings.Cut(word, ":")
		var result constant.Value
		switch name {
		case "unary":
			// unary:^:8 is UnaryOp(XOR, y, 8).
			op, prec, _ := strings.Cut(rest, ":")
			result = constant.UnaryOp(tokens[op], pop(), uint(number(prec)))
		case "binary":
			y, x := pop(), pop()
			result = constant.BinaryOp(x, tokens[rest], y)
		case "compare":
			y, x := pop(), pop()
			result = constant.MakeBool(constant.Compare(x, tokens[rest], y))
		case "shift":
			// shift:<<:12 is Shift(x, SHL, 12).
			op, count, _ := strings.Cut(rest, ":")
			result = constant.Shift(pop(), tokens[op], uint(number(count)))
		case "call":
			result = calls[rest](pop())
		case "dup":
			result = stack[len(stack)-1]
		default:
			result = made(name, rest)
		}
		stack = append(stack, result)
	}
	return pop()
}

// record runs a program and writes a record for each of the things to
// observe of its result. Where the program panics there is one record,
// whose answer is "zero" for a division by zero and "panic" otherwise.
func (r *recorder) record(observed []string, program ...string) {
	text := strings.Join(program, " ")
	write := func(name, answer string) {
		fmt.Fprintf(r.out, "%s\t%s\n", strconv.Quote(name+" "+text), strconv.Quote(shorten(answer)))
	}
	value, failure := func() (value constant.Value, failure string) {
		defer func() {
			if recovered := recover(); recovered != nil {
				failure = "panic"
				if strings.Contains(fmt.Sprint(recovered), "by zero") {
					failure = "zero"
				}
			}
		}()
		return run(program), ""
	}()
	if failure != "" {
		write("value", failure)
		return
	}
	for _, name := range observed {
		write(name, observations[name](value))
	}
}

func main() {
	count := flag.Int("n", 100000, "how many random programs to record")
	seed := flag.Uint64("seed", 1, "the seed of the random numbers")
	bits := flag.Int("bits", 6000, "the size of the largest numbers a program starts from, in bits")
	gate := flag.Bool("gate", false, "write the records of the gate: fewer and smaller")
	flag.Parse()
	if *gate {
		*count, *bits = 1200, 700
	}
	r := &recorder{
		out:    bufio.NewWriter(os.Stdout),
		random: rand.New(rand.NewPCG(*seed, 0x676f636f6e7374)),
		bits:   *bits,
	}
	defer r.out.Flush()
	if *gate {
		fixed(r, grid[:gateGrid])
	} else {
		fixed(r, grid)
	}
	for i := 0; i < *count; i++ {
		r.record(all, r.program(pick(r, 0, 1, 1, 2, 2, 3))...)
	}
}
