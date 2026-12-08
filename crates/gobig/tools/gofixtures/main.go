// Command gofixtures records what math/big answers for many operations,
// one tab-separated record per line, for the tests in src/tests to
// compare with.
//
//	cd crates/gobig/tools/gofixtures
//	GOTOOLCHAIN=go1.27.0 go run . -n 1000000 > /tmp/gobig.tsv
//	GOBIG_FIXTURES=/tmp/gobig.tsv cargo test --release -p gobig recorded
//
// A record is an operation with its operands, a tab, and Go's answer,
// each quoted by strconv.Quote. An answer longer than 64 bytes is
// recorded as # with its FNV-1a hash, a space and its length. The operation is a word such as int.add,
// and the operands follow it with a space between two. The operations
// and the forms of their answers are in int.go, rat.go and float.go.
//
// The numbers are of every size up to -words words, and many are runs of
// ones and zeros, which reach the carries and the corrections that
// evenly random bits almost never do. -seed picks other numbers.
//
//	GOTOOLCHAIN=go1.27.0 go run . -gate > ../../src/tests/recorded.tsv
//
// records the smaller file that the gate compares with.
package main

import (
	"bufio"
	"flag"
	"fmt"
	"hash/fnv"
	"math/big"
	"math/rand/v2"
	"os"
	"strconv"
	"strings"
)

// A recorder writes records and makes the operands of its operations.
type recorder struct {
	out    *bufio.Writer
	random *rand.Rand
	// words is the size of the largest numbers, in 64-bit words.
	words int
	// limit is the length of the longest answer that is recorded at
	// all, or zero for any. The gate has one: an edit can give a text
	// an exponent of hundreds of thousands, and a number of that size
	// takes a debug build of the port many seconds.
	limit int
}

// An operation records one answer for operands it makes.
type operation func(r *recorder)

// record writes one record. A panic of the operation is the answer
// "panic", as for a division by zero.
func (r *recorder) record(answer func() string, operation string, operands ...string) {
	input := strings.Join(append([]string{operation}, operands...), " ")
	text := func() (text string) {
		defer func() {
			if recover() != nil {
				text = "panic"
			}
		}()
		return answer()
	}()
	if r.limit > 0 && len(text) > r.limit {
		return
	}
	fmt.Fprintf(r.out, "%s\t%s\n", strconv.Quote(input), strconv.Quote(shorten(text)))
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

// pick returns one of the choices.
func pick[T any](r *recorder, choices ...T) T {
	return choices[r.random.IntN(len(choices))]
}

// size returns a size in bits: mostly a word or two, sometimes the
// largest, and often right at a word boundary.
func (r *recorder) size() int {
	limit := 64 * r.words
	var bits int
	switch r.random.IntN(10) {
	case 0:
		bits = r.random.IntN(8)
	case 1, 2, 3:
		bits = r.random.IntN(130)
	case 4, 5, 6:
		bits = r.random.IntN(64*4 + 2)
	case 7, 8:
		bits = r.random.IntN(limit/4 + 1)
	default:
		bits = r.random.IntN(limit + 1)
	}
	if r.random.IntN(4) == 0 {
		// At a word boundary, or one bit to either side of it.
		bits = (bits+32)/64*64 + r.random.IntN(3) - 1
	}
	return min(max(bits, 0), limit)
}

// nat returns a number that is not negative, of at most the bits given.
func (r *recorder) natOf(bits int) *big.Int {
	x := new(big.Int)
	switch r.random.IntN(6) {
	case 0, 1:
		// Evenly random bits.
		for i := 0; i < bits; i += 32 {
			x.Lsh(x, 32).Or(x, big.NewInt(int64(r.random.Uint32())))
		}
		x.Rsh(x, uint(-bits&31))
	case 2, 3, 4:
		// Runs of ones and zeros.
		one := true
		for done := 0; done < bits; {
			run := min(1+r.random.IntN(pick(r, 4, 64, 200)), bits-done)
			x.Lsh(x, uint(run))
			if one {
				x.Or(x, new(big.Int).Sub(new(big.Int).Lsh(big.NewInt(1), uint(run)), big.NewInt(1)))
			}
			one = !one
			done += run
		}
	default:
		// A power of two, or just beside one.
		x.Lsh(big.NewInt(1), uint(bits))
		x.Add(x, big.NewInt(int64(r.random.IntN(5)-2)))
		x.Abs(x)
	}
	return x
}

// nat returns a number that is not negative.
func (r *recorder) nat() *big.Int {
	return r.natOf(r.size())
}

// int returns a number of either sign.
func (r *recorder) int() *big.Int {
	x := r.nat()
	if r.random.IntN(2) == 0 {
		x.Neg(x)
	}
	return x
}

// pair returns two numbers. Often the second is made from the first, so
// that a division has a quotient worth computing and a subtraction
// cancels.
func (r *recorder) pair() (*big.Int, *big.Int) {
	x, y := r.int(), r.int()
	switch r.random.IntN(8) {
	case 0:
		y.Set(x)
	case 1:
		y.Neg(x)
	case 2:
		// A multiple, or one beside it.
		x.Mul(y, r.int())
		x.Add(x, big.NewInt(int64(r.random.IntN(3)-1)))
	case 3:
		// The same top words.
		x.Add(new(big.Int).Lsh(y, uint(r.random.IntN(130))), r.natOf(r.random.IntN(130)))
	}
	return x, y
}

// small returns a word: often a boundary of a 64-bit integer.
func (r *recorder) word() uint64 {
	switch r.random.IntN(4) {
	case 0:
		return pick[uint64](r, 0, 1, 2, 1<<31, 1<<32, 1<<63-1, 1<<63, 1<<63+1, 1<<64-1)
	case 1:
		return uint64(r.random.IntN(1000))
	default:
		return r.random.Uint64() >> r.random.IntN(64)
	}
}

// literal writes x as a Go literal in one of the bases, with a sign in
// front where it is negative.
func (r *recorder) literal(x *big.Int) string {
	sign, abs := "", new(big.Int).Abs(x)
	if x.Sign() < 0 {
		sign = "-"
	}
	form := r.random.IntN(6)
	if abs.BitLen() > 150 {
		// A long number in a low base makes a long record.
		form = form % 2 * 3
	}
	switch form {
	case 0:
		return sign + "0x" + abs.Text(16)
	case 1:
		return sign + "0b" + abs.Text(2)
	case 2:
		return sign + "0o" + abs.Text(8)
	default:
		return x.String()
	}
}

// edit changes text in a few places, with the bytes that numbers are
// written in.
func (r *recorder) edit(text string) string {
	const alphabet = "0123456789abcdefABCDEFxXoObBpPeE_.+-/ 0011"
	out := []byte(text)
	for range 1 + r.random.IntN(3) {
		at := r.random.IntN(len(out) + 1)
		char := alphabet[r.random.IntN(len(alphabet))]
		switch r.random.IntN(3) {
		case 0:
			out = append(out[:at:at], append([]byte{char}, out[at:]...)...)
		case 1:
			if at < len(out) {
				out = append(out[:at:at], out[at+1:]...)
			}
		default:
			if at < len(out) {
				out[at] = char
			}
		}
	}
	return string(out)
}

func main() {
	count := flag.Int("n", 100000, "how many records to write")
	seed := flag.Uint64("seed", 1, "the seed of the random numbers")
	words := flag.Int("words", 150, "the size of the largest numbers, in 64-bit words")
	gate := flag.Bool("gate", false, "write the records of the gate: fewer and smaller")
	flag.Parse()
	if *gate {
		*count, *words = 3000, 10
	}
	r := &recorder{
		out:    bufio.NewWriter(os.Stdout),
		random: rand.New(rand.NewPCG(*seed, 0x676f626967)),
		words:  *words,
	}
	if *gate {
		r.limit = 20000
	}
	defer r.out.Flush()
	fixed(r)
	fixedFloats(r)
	edges(r, !*gate)
	operations := append(append(intOperations, ratOperations...), floatOperations...)
	for i := 0; i < *count; i++ {
		operations[i%len(operations)](r)
	}
}
