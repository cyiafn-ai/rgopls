// Command gofixtures records what go/build and go/build/constraint answer
// for many inputs, one record per line, for the tests in src/tests.rs to
// compare with. A record is an input, a tab and Go's answer, each quoted
// by strconv.Quote.
//
//	cd crates/gobuild/tools/gofixtures
//	GOTOOLCHAIN=go1.27.0 go run . constraint > /tmp/constraint.tsv
//	GOTOOLCHAIN=go1.27.0 go run . match > /tmp/match.tsv
//
// With -seeds it records the seeds alone, which is what the gate compares
// on: see ../../CLAUDE.md. Otherwise it also edits the seeds at random
// until it has -n inputs.
package main

import (
	"bufio"
	"flag"
	"fmt"
	"go/build"
	"go/build/constraint"
	"io"
	"math/rand"
	"os"
	"strconv"
	"strings"
)

var (
	seedsOnly = flag.Bool("seeds", false, "record the seeds alone")
	count     = flag.Int("n", 200000, "how many inputs to record")
	seed      = flag.Int64("seed", 1, "the seed of the random edits")
)

func main() {
	flag.Parse()
	out := bufio.NewWriter(os.Stdout)
	defer out.Flush()
	record := func(input, answer string) {
		fmt.Fprintf(out, "%s\t%s\n", strconv.Quote(input), strconv.Quote(answer))
	}
	random := rand.New(rand.NewSource(*seed))
	switch flag.Arg(0) {
	case "constraint":
		seeds := append(constraintSeeds, constraintCases...)
		for _, line := range many(random, seeds, constraintAlphabet, constraintEdit) {
			record(line, constraintAnswer(line))
		}
	case "match":
		for _, input := range matchInputs(random) {
			record(input, matchAnswer(input))
		}
	default:
		fmt.Fprintln(os.Stderr, "usage: gofixtures [-seeds] [-n count] [-seed number] constraint|match")
		os.Exit(2)
	}
}

// constraintEdit edits a line. Three times out of four it leaves the
// keyword that the line starts with alone, so that most lines stay
// constraints.
func constraintEdit(random *rand.Rand, line string, alphabet []string) string {
	for _, keyword := range []string{"//go:build ", "// +build "} {
		if rest, ok := strings.CutPrefix(line, keyword); ok && random.Intn(4) > 0 {
			return keyword + mutate(random, rest, alphabet)
		}
	}
	return mutate(random, line, alphabet)
}

// many returns the seeds, and unless -seeds was given, edited seeds until
// there are -n texts.
func many(random *rand.Rand, seeds, alphabet []string, edit func(*rand.Rand, string, []string) string) []string {
	texts := append([]string(nil), seeds...)
	if *seedsOnly {
		return texts
	}
	seen := make(map[string]bool)
	for _, text := range texts {
		seen[text] = true
	}
	for len(texts) < *count {
		text := edit(random, seeds[random.Intn(len(seeds))], alphabet)
		if !seen[text] {
			seen[text] = true
			texts = append(texts, text)
		}
	}
	return texts
}

// mutate makes one to three random edits of text: a piece of the alphabet
// put in, a byte taken out, or a piece put over what was there.
func mutate(random *rand.Rand, text string, alphabet []string) string {
	out := []byte(text)
	for range 1 + random.Intn(3) {
		at := random.Intn(len(out) + 1)
		piece := alphabet[random.Intn(len(alphabet))]
		switch random.Intn(3) {
		case 0:
			out = append(out[:at:at], append([]byte(piece), out[at:]...)...)
		case 1:
			if at < len(out) {
				out = append(out[:at:at], out[at+1:]...)
			}
		case 2:
			end := min(at+len(piece), len(out))
			out = append(out[:at:at], append([]byte(piece), out[end:]...)...)
		}
	}
	return string(out)
}

// The tags that hold in the first of the two evaluations of a constraint.
// In the second, a tag of even length holds.
var held = map[string]bool{"linux": true, "amd64": true, "cgo": true, "a": true, "go1.18": true}

func constraintAnswer(line string) string {
	var out strings.Builder
	fmt.Fprintf(&out, "gobuild=%v plusbuild=%v\n", constraint.IsGoBuild(line), constraint.IsPlusBuild(line))
	x, err := constraint.Parse(line)
	if err != nil {
		fmt.Fprintf(&out, "error: %v", err)
		if syntax, ok := err.(*constraint.SyntaxError); ok {
			fmt.Fprintf(&out, " @%d", syntax.Offset)
		}
		return out.String()
	}
	fmt.Fprintf(&out, "parse: %s\n", x)
	first := x.Eval(func(tag string) bool { return held[tag] })
	second := x.Eval(func(tag string) bool { return len(tag)%2 == 0 })
	fmt.Fprintf(&out, "eval: %v %v\n", first, second)
	if lines, err := constraint.PlusBuildLines(x); err != nil {
		fmt.Fprintf(&out, "pluserror: %v\n", err)
	} else {
		fmt.Fprintf(&out, "plus: %s\n", strings.Join(lines, "|"))
	}
	fmt.Fprintf(&out, "version: %s", constraint.GoVersion(x))
	return out.String()
}

// matchInputs returns the inputs of the match records: a line that says
// what the build is for, the name of a file, and its content.
func matchInputs(random *rand.Rand) []string {
	var inputs []string
	add := func(context, name, content string) {
		inputs = append(inputs, context+"\n"+name+"\n"+content)
	}
	for i, name := range names {
		for j := range 3 {
			add(contexts[(i+j)%len(contexts)], name, contents[(i*3+j)%len(contents)])
		}
	}
	for i, content := range contents {
		for j, name := range []string{"x.go", "x.c", "x_test.go"} {
			add(contexts[(i+j)%len(contexts)], name, content)
		}
		add(contexts[i%len(contexts)], "x.go", "\xef\xbb\xbf"+content)
	}
	// A file named for a system is for that system only, and "unix" holds
	// on some systems.
	for _, goos := range knownOS {
		add("linux amd64 1 27 - -", "x_"+goos+".go", contents[0])
		add(goos+" amd64 1 27 - -", "x.go", "//go:build unix\n\npackage p\n")
	}
	for _, goarch := range knownArch {
		add("linux amd64 1 27 - -", "x_"+goarch+".go", contents[0])
		add("linux "+goarch+" 1 27 - -", "x_"+goarch+".go", contents[0])
	}
	inputs = append(inputs, matchCases...)
	if *seedsOnly {
		return inputs
	}
	pick := func(from, alphabet []string) string {
		text := from[random.Intn(len(from))]
		if random.Intn(3) > 0 {
			text = mutate(random, text, alphabet)
		}
		return text
	}
	seen := make(map[string]bool)
	for len(inputs) < *count {
		context := contexts[random.Intn(len(contexts))]
		name := pick(names, nameAlphabet)
		if strings.ContainsAny(name, "\n/") {
			continue
		}
		input := context + "\n" + name + "\n" + pick(contents, contentAlphabet)
		if !seen[input] {
			seen[input] = true
			inputs = append(inputs, input)
		}
	}
	return inputs
}

func matchAnswer(input string) string {
	fields := strings.SplitN(input, "\n", 3)
	about := strings.Split(fields[0], " ")
	release, err := strconv.Atoi(about[3])
	if err != nil {
		panic(err)
	}
	context := build.Context{
		GOOS:       about[0],
		GOARCH:     about[1],
		Compiler:   "gc",
		CgoEnabled: about[2] == "1",
		BuildTags:  list(about[4]),
		ToolTags:   list(about[5]),
		OpenFile: func(string) (io.ReadCloser, error) {
			return io.NopCloser(strings.NewReader(fields[2])), nil
		},
	}
	for minor := 1; minor <= release; minor++ {
		context.ReleaseTags = append(context.ReleaseTags, "go1."+strconv.Itoa(minor))
	}
	match, err := context.MatchFile("/d", fields[1])
	if err != nil {
		// A name that is not UTF-8 is recorded as Go prints it in JSON.
		return "error: " + string([]rune(err.Error()))
	}
	return strconv.FormatBool(match)
}

// list splits the tags of a context line, where "-" stands for none.
func list(tags string) []string {
	if tags == "-" {
		return nil
	}
	return strings.Split(tags, ",")
}
