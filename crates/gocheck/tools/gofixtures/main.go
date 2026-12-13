// Command gofixtures records what go/types says of small packages, for
// the Rust checker to be compared with.
//
// Each line of the output is a record: an input and Go's answer, both
// quoted by strconv.Quote, with a tab between them. The input is
// "check", "v=" and the language version, and one word per file of the
// package: its source with every byte that is not a visible ASCII
// character, the percent sign and the colon written as % and two
// hexadecimal digits. A word that starts with a colon is the import
// path of another package, whose files are the words after it: the
// packages before it can import it. The answer is "unbuilt" for a package outside
// what the Rust checker checks, "overflow" for one on which Go's
// checker overflows its stack, or nine parts with " | " between
// them: the errors, what is recorded for each expression, the
// identifiers that declare, the identifiers that use, the scopes, the
// objects without a name, the type sets of the interface types, what
// the selectors select, and the instances of generic types. A part
// over 64 bytes is written as its hash and its length.
//
//	go run . -n 300000 > /tmp/gocheck.tsv
//	go run . -gate hand > /tmp/hand.tsv (its first 1,200 lines are recorded.tsv, the next 800 recorded2.tsv, the rest recorded3.tsv)
//	go run . -gate random > /tmp/random.tsv (its thirds are random.tsv, random2.tsv and random3.tsv)
//	go run . -gate bodiless > ../../src/tests/bodiless.tsv (packages by hand and 400 random ones without bodies)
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

// program is the input of the record of a package. A source that
// starts with a colon is no file: it is the path of a package that
// the files after it are, for the packages before it to import.
func program(version string, sources []string) []string {
	words := []string{"v=" + version}
	if bodiless {
		words = append(words, noBodies)
	}
	for _, source := range sources {
		if path, ok := strings.CutPrefix(source, ":"); ok {
			words = append(words, ":"+escape(path))
		} else {
			words = append(words, escape(source))
		}
	}
	return words
}

// noBodies is the word of a record after the version that says that
// function bodies are not checked, as Go's IgnoreFuncBodies.
const noBodies = "nobodies"

// bodiless says that the records of this run do not check function
// bodies: -nobodies, or the gate file of such records.
var bodiless bool

// write writes a record: the package and the answer for it.
func write(out *bufio.Writer, words []string, answer string) {
	fmt.Fprintf(out, "%s\t%s\n", strconv.Quote("check "+strings.Join(words, " ")), strconv.Quote(answer))
}

// sequence gives the packages of a run one after the other: the ones
// written by hand, each at two versions, and the ones written for a
// version of their own, unless the random file of the gate is asked
// for, and then the random ones.
func sequence(gate string, count int, seed uint64) func() (string, []string, bool) {
	var hand [][]string
	var own []versioned
	if gate != "random" {
		hand = written()
		own = versionedPackages
	}
	g := &generator{random: rand.New(rand.NewPCG(seed, 41))}
	versions := []string{"", "go1.12"}
	switch gate {
	case "hand":
		count = 0
	case "random":
		count = 1200
	case "bodiless":
		versions, own, count = versions[:1], nil, 400
	default:
		g.corpus = fromGo()
	}
	at := 0
	return func() (string, []string, bool) {
		at++
		n := len(versions) * len(hand)
		if i := at - 1; i < n {
			return versions[i%len(versions)], hand[i/len(versions)], true
		}
		if i := at - 1 - n; i < len(own) {
			return own[i].version, own[i].files, true
		}
		if at > n+len(own)+count {
			return "", nil, false
		}
		version, sources := g.pkg()
		return version, sources, true
	}
}

func main() {
	count := flag.Int("n", 100000, "how many random packages")
	seed := flag.Uint64("seed", 1, "the seed of the random packages")
	gate := flag.String("gate", "", "record a file of the gate: hand, random or bodiless")
	flag.BoolVar(&bodiless, "nobodies", false, "check no function bodies, as Go's IgnoreFuncBodies")
	one := flag.String("run", "", "print the answer of this record and stop")
	from := flag.Int("from", -1, "record the packages from this one on, in this process: what survive asks")
	show := flag.Int("show", -1, "print the package of this number without asking Go, and stop: for a recording that hangs")
	flag.Parse()
	bodiless = bodiless || *gate == "bodiless"
	if what, words, ok := strings.Cut(*one, " "); ok {
		full = true
		fmt.Println(observeCheck(what, strings.Fields(words)))
		return
	}
	next := sequence(*gate, *count, *seed)
	if *show >= 0 {
		for range *show {
			next()
		}
		version, sources, _ := next()
		fmt.Println("check " + strings.Join(program(version, sources), " "))
		return
	}
	if *from < 0 {
		survive(next, os.Args[1:])
		return
	}
	out := bufio.NewWriter(os.Stdout)
	for i := 0; ; i++ {
		version, sources, ok := next()
		if !ok {
			return
		}
		if i < *from {
			continue
		}
		if i == *from {
			// Says that Go is asked from here on: see patience.
			out.WriteString("\n")
			out.Flush()
		}
		words := program(version, sources)
		write(out, words, observeCheck("check", words))
		// The process may not live to write the next one.
		out.Flush()
	}
}
