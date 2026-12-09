// Command gofixtures records what go/types answers for many small
// programs, one tab-separated record per line, for the tests in
// src/tests to compare with.
//
//	cd crates/gotypes/tools/gofixtures
//	GOTOOLCHAIN=go1.27.0 go run . -n 300000 > /tmp/gotypes.tsv
//	GOTYPES_FIXTURES=/tmp/gotypes.tsv cargo test --release -p gotypes recorded
//
// A record is what is observed and a program, a tab, and Go's answer,
// each quoted by strconv.Quote. An answer longer than 64 bytes is
// recorded as # with its FNV-1a hash, a space and its length.
//
// A program is words with a space between two. A program of types runs
// on a stack of types and objects: a word makes one (basic:2 is int) or
// takes those on top and puts a result there (slice). run in types.go has
// every word, and observe says what is recorded of the result. A program
// of scopes makes scopes and asks them questions: the answer is the
// answers in order. scopes.go has its words.
//
//	GOTOOLCHAIN=go1.27.0 go run . -gate types > ../../src/tests/recorded.tsv
//	GOTOOLCHAIN=go1.27.0 go run . -gate members > ../../src/tests/members.tsv
//	GOTOOLCHAIN=go1.27.0 go run . -gate generics > ../../src/tests/generics.tsv
//	GOTOOLCHAIN=go1.27.0 go run . -gate methods > ../../src/tests/methods.tsv
//	GOTOOLCHAIN=go1.27.0 go run . -gate implements > ../../src/tests/implements.tsv
//	GOTOOLCHAIN=go1.27.0 go run . -gate unify > ../../src/tests/unify.tsv
//	GOTOOLCHAIN=go1.27.0 go run . -gate infer > ../../src/tests/infer.tsv
//	GOTOOLCHAIN=go1.27.0 go run . -gate exprs > ../../src/tests/exprs.tsv
//
// record the eight smaller files that the gate compares with, which are
// one run in eight parts: the second has the records of members.go, the
// third those of generics.go, the fourth those of methods.go, the
// fifth those of implements.go, the sixth those of unify.go, the
// seventh those of infer.go and the eighth those of exprs.go. And
//
//	GOTOOLCHAIN=go1.27.0 go run . -run 'text basic:2 slice'
//
// prints the whole answer of one record.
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

// A recorder writes records and makes the programs of them.
type recorder struct {
	out    *bufio.Writer
	random *rand.Rand
	// sizes makes the random programs of sizes, so that they do not
	// change the others.
	sizes *rand.Rand
	// members makes the random programs of types with fields and
	// methods to look up.
	members *rand.Rand
	// generics makes the random programs of instances.
	generics *rand.Rand
	// part is the part of the run that is written: types, members,
	// generics, methods, implements, or all of it where it is empty.
	part string
	// methods makes the random programs of generic types with methods.
	methods *rand.Rand
	// within is the part that the records being written belong to
	// whatever they observe: generics or methods, or none.
	within string
	// bounds makes the random constraints and what is held against
	// them.
	bounds *rand.Rand
	// quiet leaves the records of the implements part out, which the
	// gate takes of its first rounds only.
	quiet bool
	// unifier makes the random programs of unification.
	unifier *rand.Rand
	// calm leaves the records of unification out, which the gate
	// takes of its first rounds only.
	calm bool
	// inference makes the random programs of inference.
	inference *rand.Rand
	// still leaves the records of inference out, which the gate
	// takes of its first rounds only.
	still bool
	// exprs makes the sources of expressions.
	exprs *exprs
}

// section is the part of the run that a record of what belongs to.
func (r *recorder) section(what string) string {
	switch {
	case what == "unify", what == "infer":
		return what
	case what == "expr":
		return "exprs"
	case implKinds[what]:
		return "implements"
	case r.within != "":
		return r.within
	case memberKinds[what]:
		return "members"
	}
	return "types"
}

// memberKinds are the records of the members part.
var memberKinds = map[string]bool{"look": true, "mset": true, "missing": true}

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

func number(text string) int {
	n, err := strconv.Atoi(text)
	if err != nil {
		panic(err)
	}
	return n
}

// record writes one record: what is observed, the program, and the
// answer that answer gives for them.
func (r *recorder) record(what string, program []string, answer func(string, []string) string) {
	input := what + " " + strings.Join(program, " ")
	if r.part != "" && r.part != r.section(what) || r.quiet && implKinds[what] || r.calm && what == "unify" ||
		r.still && what == "infer" {
		return
	}
	if answer := answer(what, program); answer != skipped {
		fmt.Fprintf(r.out, "%s\t%s\n", strconv.Quote(input), strconv.Quote(shorten(answer)))
	}
}

// types records every observation of the result of a program of types.
func (r *recorder) types(program []string) {
	for _, what := range observations {
		r.record(what, program, observe)
	}
	r.record("set", program, observeSet)
	r.record("size", program, observeSize)
	r.record("core", program, observeCore)
}

func main() {
	count := flag.Int("n", 100000, "how many random programs")
	seed := flag.Uint64("seed", 1, "the seed of the random programs")
	gate := flag.String("gate", "", "record this part of the small run of the gate: types, members, generics, methods, implements, unify, infer or exprs")
	one := flag.String("run", "", "print the answer of this record and stop")
	flag.Parse()
	if what, program, ok := strings.Cut(*one, " "); ok {
		answer := observe
		switch what {
		case "scopes":
			answer = scopes
		case "set":
			answer = observeSet
		case "same":
			answer = observeSame
		case "size":
			answer = observeSize
		case "sizesfor":
			answer = observeSizesFor
		case "look":
			answer = observeLook
		case "mset":
			answer = observeMset
		case "missing":
			answer = observeMissing
		case "inst":
			answer = observeInst
		case "meth":
			answer = observeMethods
		case "impl", "sat":
			answer = observeImpl
		case "assert":
			answer = observeAssert
		case "core":
			answer = observeCore
		case "valid":
			answer = observeValid
		case "unify":
			answer = observeUnify
		case "infer":
			answer = observeInfer
		case "expr":
			answer = observeExpr
		}
		fmt.Println(answer(what, strings.Fields(program)))
		return
	}
	// The gate takes fewer programs of instances and of their methods,
	// which are long, so that each file stays under a megabyte.
	generic, methodful, bounded, unified, inferred := *count, *count, *count, *count, *count
	if *gate != "" {
		*count, generic, methodful, bounded, unified, inferred = 1500, 960, 720, 220, 1500, 1500
	}
	r := &recorder{out: bufio.NewWriter(os.Stdout), part: *gate, random: rand.New(rand.NewPCG(*seed, 27)),
		sizes: rand.New(rand.NewPCG(*seed, 28)), members: rand.New(rand.NewPCG(*seed, 29)),
		generics: rand.New(rand.NewPCG(*seed, 30)), methods: rand.New(rand.NewPCG(*seed, 31)),
		bounds: rand.New(rand.NewPCG(*seed, 32)), unifier: rand.New(rand.NewPCG(*seed, 33)),
		inference: rand.New(rand.NewPCG(*seed, 34)), exprs: &exprs{random: rand.New(rand.NewPCG(*seed, 35))}}
	defer r.out.Flush()
	for _, program := range fixed() {
		r.types(program)
	}
	for _, program := range fixedSets() {
		r.types(program)
	}
	for _, program := range fixedPairs() {
		r.record("same", program, observeSame)
	}
	r.fixedSizes()
	r.fixedMembers()
	r.fixedGenerics()
	r.fixedMethods()
	r.fixedImplements()
	r.fixedUnify()
	r.fixedInfer()
	r.fixedExprs()
	for _, program := range fixedScopes {
		r.record("scopes", strings.Fields(program), scopes)
	}
	for i := 0; i < *count; i++ {
		if i%4 == 0 {
			r.record("size", r.sized(1+r.sizes.IntN(4)), observeSize)
		}
		if i%4 == 1 {
			r.members3(r.memberType(1 + r.members.IntN(4)))
		}
		if i%4 == 2 && i < generic {
			r.instance(newGen(r.generics).program())
		}
		if i%8 == 3 && i < generic {
			r.instancePair(newGen(r.generics).pair())
		}
		if i%4 == 0 && i < methodful {
			r.methodful3(i / 4)
		}
		r.quiet = i >= bounded
		if i%2 == 1 && !r.quiet {
			r.bounded()
		}
		r.calm = i >= unified
		if i%2 == 0 && !r.calm {
			r.record("unify", (&unifying{random: r.unifier}).program(), observeUnify)
		}
		r.still = i >= inferred
		if !r.still {
			r.record("infer", (&inferring{unifying: unifying{random: r.inference}}).program(), observeInfer)
		}
		r.record("expr", []string{escape(r.exprs.source(*gate == ""))}, observeExpr)
		if i%8 == 7 {
			r.record("scopes", r.scopeProgram(), scopes)
		} else if i%8 >= 4 {
			pair := r.pair()
			r.record("same", pair, observeSame)
			r.unified(pair)
		} else {
			r.types(r.program())
		}
	}
}
