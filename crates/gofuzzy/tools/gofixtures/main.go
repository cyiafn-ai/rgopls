// Command gofixtures records how gopls's fuzzy matchers score random
// patterns and candidates, one tab-separated record per line, for the
// tests in src to compare with. It is built with a copy of gopls's
// internal/fuzzy package beside it, which record.sh makes:
//
//	cd crates/gofuzzy/tools/gofixtures
//	sh record.sh -seeds > ../../src/fuzzed.tsv
//	sh record.sh > /tmp/gofuzzy.tsv
//	GOFUZZY_FIXTURES=/tmp/gofuzzy.tsv cargo test --release -p gofuzzy fixtures
//
// The input of a record is a kind, a tab, a pattern, a tab and
// candidates, one a line. The kind M scores each candidate with one
// fuzzy.Matcher and answers the bits of the score and the matched
// ranges; S matches each with one fuzzy.SymbolMatcher, the chunks of a
// candidate split by U+001F, and answers the start and the bits of the
// score, or -1; B answers fuzzy.BestMatch of the candidates. Both sides
// are quoted by strconv.Quote.
package main

import (
	"bufio"
	"flag"
	"fmt"
	"math"
	"math/rand"
	"os"
	"strconv"
	"strings"

	"rgopls/gofuzzy/gofixtures/fuzzy"
)

func main() {
	seeds := flag.Bool("seeds", false, "record the 3,000 seeds")
	n := flag.Int("n", 200000, "how many random records to record")
	seed := flag.Int64("seed", 1, "the seed of the random records")
	flag.Parse()
	if *seeds {
		*n, *seed = 3000, 7
	}
	out := bufio.NewWriter(os.Stdout)
	defer out.Flush()
	rng := rand.New(rand.NewSource(*seed))
	for range *n {
		kind, pattern, candidates := record(rng)
		input := kind + "\t" + pattern + "\t" + strings.Join(candidates, "\n")
		fmt.Fprintf(out, "%s\t%s\n", strconv.Quote(input), strconv.Quote(answer(kind, pattern, candidates)))
	}
}

func answer(kind, pattern string, candidates []string) string {
	var b strings.Builder
	switch kind {
	case "M":
		m := fuzzy.NewMatcher(pattern)
		for _, c := range candidates {
			fmt.Fprintf(&b, "%08x", math.Float32bits(m.Score(c)))
			for _, at := range m.MatchedRanges() {
				fmt.Fprintf(&b, " %d", at)
			}
			b.WriteString("\n")
		}
	case "S":
		m := fuzzy.NewSymbolMatcher(pattern)
		for _, c := range candidates {
			start, score := m.Match(strings.Split(c, "\x1f"))
			if start < 0 {
				b.WriteString("-1\n")
			} else {
				fmt.Fprintf(&b, "%d %016x\n", start, math.Float64bits(score))
			}
		}
	default:
		b.WriteString(fuzzy.BestMatch(pattern, candidates))
	}
	return b.String()
}

const (
	letters  = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ"
	others   = "0123456789._/:- "
	nonASCII = "éÉİßKſ世ǅΣ"
)

var words = []string{"foo", "Bar", "baz", "HTTP", "Server", "fmt", "Println", "ctx", "URL", "x", "ID", "New", "get", "Set"}

func char(rng *rand.Rand) string {
	switch r := rng.Intn(20); {
	case r < 14:
		return string(letters[rng.Intn(len(letters))])
	case r < 18:
		return string(others[rng.Intn(len(others))])
	default:
		runes := []rune(nonASCII)
		return string(runes[rng.Intn(len(runes))])
	}
}

func text(rng *rand.Rand, max int) string {
	var b strings.Builder
	n := rng.Intn(max + 1)
	for b.Len() < n {
		if rng.Intn(3) == 0 {
			b.WriteString(words[rng.Intn(len(words))])
		} else {
			b.WriteString(char(rng))
		}
	}
	return b.String()
}

func length(rng *rand.Rand) int {
	switch r := rng.Intn(20); {
	case r == 0:
		return 0
	case r < 16:
		return 1 + rng.Intn(6)
	case r < 19:
		return 7 + rng.Intn(20)
	default:
		return 60 + rng.Intn(20)
	}
}

// around builds a candidate from the pattern: its runes in order, some
// in the other case, with text between them.
func around(rng *rand.Rand, pattern string) string {
	var b strings.Builder
	if rng.Intn(2) == 0 {
		b.WriteString(text(rng, 8))
	}
	for _, r := range pattern {
		s := string(r)
		if rng.Intn(4) == 0 {
			if rng.Intn(2) == 0 {
				s = strings.ToUpper(s)
			} else {
				s = strings.ToLower(s)
			}
		}
		b.WriteString(s)
		if rng.Intn(3) == 0 {
			b.WriteString(text(rng, 4))
		}
	}
	if rng.Intn(2) == 0 {
		b.WriteString(text(rng, 8))
	}
	return b.String()
}

func record(rng *rand.Rand) (kind, pattern string, candidates []string) {
	kind = []string{"M", "M", "M", "M", "M", "S", "S", "S", "S", "B"}[rng.Intn(10)]
	pattern = text(rng, length(rng))
	for range 1 + rng.Intn(6) {
		var c string
		switch r := rng.Intn(10); {
		case r < 6:
			c = around(rng, pattern)
		case r < 8:
			c = text(rng, length(rng)*2)
		case r < 9:
			c = strings.Repeat(around(rng, pattern), 1+rng.Intn(12))
		default:
			c = ""
		}
		if kind == "S" {
			c = split(rng, c)
		}
		candidates = append(candidates, c)
	}
	return kind, pattern, candidates
}

// split cuts a candidate into chunks at random bytes of ASCII.
func split(rng *rand.Rand, c string) string {
	var b strings.Builder
	for i := range len(c) {
		if c[i] < 0x80 && rng.Intn(6) == 0 {
			b.WriteByte(0x1f)
		}
		b.WriteByte(c[i])
	}
	return b.String()
}
