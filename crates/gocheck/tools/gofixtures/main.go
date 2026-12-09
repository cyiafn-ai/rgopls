// Command gofixtures records what go/types says of small packages, for
// the Rust checker to be compared with.
//
// Each line of the output is a record: an input and Go's answer, both
// quoted by strconv.Quote, with a tab between them. The input is
// "check", "v=" and the language version, and one word per file of the
// package: its source with every byte that is not a visible ASCII
// character, the percent sign and the colon written as % and two
// hexadecimal digits. The answer is "unbuilt" for a package outside
// what the Rust checker checks, or seven parts with " | " between
// them: the errors, what is recorded for each expression, the
// identifiers that declare, the identifiers that use, the scopes, the
// objects without a name, and the type sets of the interface types. A
// part over 64 bytes is written as its hash and its length.
//
//	go run . -n 300000 > /tmp/gocheck.tsv
//	go run . -gate hand > ../../src/tests/recorded.tsv
//	go run . -gate random > ../../src/tests/random.tsv
//	go run . -run "check v= package%20p"
package main

import (
	"bufio"
	"flag"
	"fmt"
	"hash/fnv"
	"math/rand/v2"
	"os"
	"strconv"
	"strings"
)

// longest is the length of the longest part that is recorded as it is.
const longest = 64

// full keeps every part of an answer as it is: -run sets it.
var full bool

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

// escape writes bytes as part of a word of a program: a byte that is not
// a visible ASCII character, the percent sign and the colon, as % and two
// hexadecimal digits.
func escape(text string) string {
	var out strings.Builder
	for i := 0; i < len(text); i++ {
		if c := text[i]; c <= ' ' || c >= 0x7f || c == '%' || c == ':' {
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

// record writes the record of a package.
func record(out *bufio.Writer, version string, sources []string) {
	program := []string{"v=" + version}
	for _, source := range sources {
		program = append(program, escape(source))
	}
	answer := observeCheck("check", program)
	fmt.Fprintf(out, "%s\t%s\n", strconv.Quote("check "+strings.Join(program, " ")), strconv.Quote(answer))
}

func main() {
	count := flag.Int("n", 100000, "how many random packages")
	seed := flag.Uint64("seed", 1, "the seed of the random packages")
	gate := flag.String("gate", "", "record a file of the gate: hand or random")
	one := flag.String("run", "", "print the answer of this record and stop")
	flag.Parse()
	if what, program, ok := strings.Cut(*one, " "); ok {
		full = true
		fmt.Println(observeCheck(what, strings.Fields(program)))
		return
	}
	out := bufio.NewWriter(os.Stdout)
	defer out.Flush()
	if *gate != "random" {
		for _, sources := range written() {
			for _, version := range []string{"", "go1.12"} {
				record(out, version, sources)
			}
		}
	}
	g := &generator{random: rand.New(rand.NewPCG(*seed, 41))}
	switch *gate {
	case "hand":
		return
	case "random":
		*count = 1200
	default:
		g.corpus = fromGo()
	}
	for range *count {
		version, sources := g.pkg()
		record(out, version, sources)
	}
}
