// Command gofixtures records what Go's regexp package answers for many
// patterns and texts, one tab-separated record per line, for the test in
// src/tests/fixtures.rs to compare with.
//
//	GOTOOLCHAIN=go1.27.0 go run crates/goregexp/tools/gofixtures/main.go > /tmp/regexp.tsv
//	GOREGEXP_FIXTURES=/tmp/regexp.tsv cargo test --release -p goregexp fixtures
//
// The seeds are the patterns of the two RE2 corpora that ship with Go, each
// with the texts the corpus tries it on, and every string literal in the
// tests of Go's own regexp packages. Each seed is tried as written and after
// a few random edits, so the records cover patterns that fail to compile as
// well as ones that match.
//
// Every Unicode category, script and alias is a seed too, as \p{Name}, with
// a text of the first and last character of each of its ranges and their
// neighbours, and a text of every character that has a case variant.
//
// Records, with every field but the last quoted by strconv.Quote:
//
//	compile  pattern  "ok" and the group count, or the error, quoted
//	find     pattern  text  FindAllSubmatchIndex
//	replace  pattern  text  template  ReplaceAllString, quoted
package main

import (
	"bufio"
	"compress/bzip2"
	"fmt"
	"go/scanner"
	"go/token"
	"io"
	"math/rand"
	"os"
	"path/filepath"
	"regexp"
	"runtime"
	"sort"
	"strconv"
	"strings"
	"unicode"
	"unicode/utf8"
)

// alphabet holds what an edit may insert: the characters that mean something
// in a pattern, and a few that take part in case folding or are not ASCII.
var alphabet = []string{
	"(", ")", "[", "]", "{", "}", "|", "*", "+", "?", "^", "$", ".", "\\", "-", ",", ":",
	"0", "1", "2", "9", "a", "b", "A", "B", "k", "K", "s", "<", ">", "P", "i", "U", "m", "=", "!",
	"x", "Q", "E", "d", "D", "w", "W", "S", "z", "_", "n", " ", "\n", "日", "ſ", "K", "é", "�",
	"(?i)", "(?m)", "(?s)", "(?U)", "(?:", "[^", "[[:alpha:]]", "\\b", "\\B", "{2}", "{0,1}", "{2,}", "*?", "+?", "??",
	"p", "L", "^", "\\p{", "\\pL", "\\P", "\\p{Greek}", "\\p{^Lu}",
}

var texts = []string{
	"", "a", "b", "ab", "ba", "abc", "aab", "aaa", "abcabc", "xyz", "a\nb", "\n", "\n\n", "foo bar",
	"ABC", "aBc", "ß", "ẞ", "日本語", "K", "ſ", "\xff", "a\xffb", "hello, world", "123", "a1b2", "x-y", "_",
	" ", "ab\nab\n", "σς", "Σ", "aaaaaaaaaa", "abababab", "\x00", "�", "a b c", "xay", "é", "é",
}

var templates = []string{"x", "", "$0", "<$1>", "${1}y$2", "$$", "$name$foo", "$1x", "${2", "$10$é"}

// A case is a pattern and the texts to try it on.
type testCase struct {
	pattern string
	texts   []string
}

func main() {
	random := rand.New(rand.NewSource(1))
	literals, cases := seeds()
	for _, literal := range literals {
		cases = append(cases, testCase{pattern: literal})
	}
	cases = append(cases, unicodeClasses()...)
	seen := map[string]bool{}
	out := bufio.NewWriter(os.Stdout)
	defer out.Flush()
	for _, c := range cases {
		edited := []string{c.pattern}
		for range 2 {
			edited = append(edited, mutate(random, c.pattern))
		}
		for _, pattern := range edited {
			if utf8.ValidString(pattern) && len(pattern) < 200 && !seen[pattern] {
				seen[pattern] = true
				record(out, random, pattern, append(c.texts, literals...))
			}
		}
	}
}

// record writes every record for one pattern.
// The texts are the case's own, then a few picked at random from corpus.
func record(out *bufio.Writer, random *rand.Rand, pattern string, corpus []string) {
	quoted := strconv.Quote(pattern)
	re, err := regexp.Compile(pattern)
	if err != nil {
		fmt.Fprintf(out, "compile\t%s\t%s\n", quoted, strconv.Quote(err.Error()))
		return
	}
	fmt.Fprintf(out, "compile\t%s\tok %d\n", quoted, re.NumSubexp())
	own := len(corpus) - literalCount
	tried := append([]string{strip(pattern)}, corpus[:own]...)
	for range 4 {
		tried = append(tried, texts[random.Intn(len(texts))])
	}
	for range 2 {
		tried = append(tried, corpus[own+random.Intn(literalCount)])
	}
	for _, text := range tried {
		fmt.Fprintf(out, "find\t%s\t%s\t%s\n", quoted, strconv.Quote(text), groups(re.FindAllSubmatchIndex([]byte(text), -1)))
	}
	for _, text := range tried[:4] {
		if !utf8.ValidString(text) {
			continue
		}
		template := templates[random.Intn(len(templates))]
		replaced := re.ReplaceAllString(text, template)
		fmt.Fprintf(out, "replace\t%s\t%s\t%s\t%s\n", quoted, strconv.Quote(text), strconv.Quote(template), strconv.Quote(replaced))
	}
}

// unicodeClasses returns a few patterns for each name that \p{...} accepts.
func unicodeClasses() []testCase {
	tables := map[string]*unicode.RangeTable{}
	for name, table := range unicode.Categories {
		tables[name] = table
	}
	for name, table := range unicode.Scripts {
		tables[name] = table
	}
	for alias, name := range unicode.CategoryAliases {
		tables[alias] = unicode.Categories[name]
	}
	tables["Any"] = nil
	tables["ASCII"] = &unicode.RangeTable{R16: []unicode.Range16{{Lo: 0, Hi: 0x7f, Stride: 1}}}
	tables["Assigned"] = unicode.Cn
	names := make([]string, 0, len(tables))
	for name := range tables {
		names = append(names, name)
	}
	sort.Strings(names)
	folding := foldingText()
	var cases []testCase
	for _, name := range names {
		edges := edgeText(tables[name])
		loose := strings.ToLower(strings.ReplaceAll(name, "_", " "))
		cases = append(cases,
			testCase{`\p{` + name + `}+`, []string{edges}},
			testCase{`\P{` + name + `}+`, []string{edges}},
			testCase{`(?i)\p{` + name + `}+`, []string{edges, folding}},
			testCase{`(?i)[^\p{` + loose + `}\n]`, []string{folding}},
			testCase{`[\p{^` + name + `}a-c]+`, []string{edges}},
		)
		if len(name) == 1 {
			cases = append(cases, testCase{`\p` + name + `+|\P` + name + `{2}`, []string{edges}})
		}
	}
	return cases
}

// edgeText returns the first and the last character of every range of
// table, each with the character on its far side.
func edgeText(table *unicode.RangeTable) string {
	var text strings.Builder
	if table == nil {
		return "a\x00\U0010ffff"
	}
	inside := false
	for r := rune(0); r <= unicode.MaxRune; r++ {
		if now := unicode.Is(table, r); now != inside {
			inside = now
			for _, edge := range []rune{r - 1, r} {
				if utf8.ValidRune(edge) {
					text.WriteRune(edge)
				}
			}
		}
	}
	return text.String()
}

// foldingText returns every character that has a case variant.
func foldingText() string {
	var text strings.Builder
	for r := rune(0); r <= unicode.MaxRune; r++ {
		if unicode.SimpleFold(r) != r {
			text.WriteRune(r)
		}
	}
	return text.String()
}

// groups prints the offsets of every match and its groups.
func groups(matches [][]int) string {
	var b strings.Builder
	for _, match := range matches {
		b.WriteByte('[')
		for i := 0; i < len(match); i += 2 {
			if i > 0 {
				b.WriteByte(' ')
			}
			if match[i] < 0 {
				b.WriteByte('-')
			} else {
				fmt.Fprintf(&b, "%d-%d", match[i], match[i+1])
			}
		}
		b.WriteByte(']')
	}
	return b.String()
}

// strip is the pattern without the characters that mean something in one,
// which is often a text the pattern matches.
func strip(pattern string) string {
	return strings.Map(func(r rune) rune {
		if strings.ContainsRune(`\.+*?()|[]{}^$`, r) {
			return -1
		}
		return r
	}, pattern)
}

// mutate applies one to three random edits to a pattern.
func mutate(random *rand.Rand, pattern string) string {
	runes := []rune(pattern)
	for range 1 + random.Intn(3) {
		at := random.Intn(len(runes) + 1)
		insert := []rune(alphabet[random.Intn(len(alphabet))])
		switch random.Intn(4) {
		case 0:
			runes = append(runes[:at:at], append(insert, runes[at:]...)...)
		case 1:
			if at < len(runes) {
				runes = append(runes[:at:at], runes[at+1:]...)
			}
		case 2:
			if at < len(runes) {
				runes = append(runes[:at:at], append(insert, runes[at+1:]...)...)
			}
		case 3:
			if at < len(runes) {
				end := at + 1 + random.Intn(len(runes)-at)
				runes = append(runes[:end:end], append(append([]rune{}, runes[at:end]...), runes[end:]...)...)
			}
		}
	}
	return string(runes)
}

// literalCount is how many string literals seeds found.
var literalCount int

// seeds returns the string literals of Go's regexp tests, each of which is
// tried as a pattern and as a text, and the cases of its RE2 corpora.
func seeds() (literals []string, cases []testCase) {
	dir := filepath.Join(runtime.GOROOT(), "src", "regexp")
	files, _ := filepath.Glob(filepath.Join(dir, "*_test.go"))
	more, _ := filepath.Glob(filepath.Join(dir, "syntax", "*_test.go"))
	for _, file := range append(files, more...) {
		literals = append(literals, stringLiterals(file)...)
	}
	literalCount = len(literals)
	search, err := os.Open(filepath.Join(dir, "testdata", "re2-search.txt"))
	if err != nil {
		panic(err)
	}
	cases = re2(search, 1)
	exhaustive, err := os.Open(filepath.Join(dir, "testdata", "re2-exhaustive.txt.bz2"))
	if err != nil {
		panic(err)
	}
	// The exhaustive corpus has far more cases than a comparison needs.
	return literals, append(cases, re2(bzip2.NewReader(exhaustive), 40)...)
}

// stringLiterals returns the value of every short string literal in a Go file.
func stringLiterals(file string) []string {
	src, err := os.ReadFile(file)
	if err != nil {
		panic(err)
	}
	var s scanner.Scanner
	fset := token.NewFileSet()
	s.Init(fset.AddFile(file, fset.Base(), len(src)), src, nil, 0)
	var found []string
	for {
		_, tok, lit := s.Scan()
		if tok == token.EOF {
			return found
		}
		if value, err := strconv.Unquote(lit); tok == token.STRING && err == nil && len(value) < 80 {
			found = append(found, value)
		}
	}
}

// re2 reads an RE2 test log, which lists texts and then the patterns to
// try on them, over and over. It keeps one pattern in every `every`.
func re2(log io.Reader, every int) []testCase {
	var cases []testCase
	var texts []string
	inTexts := false
	count := 0
	lines := bufio.NewScanner(log)
	lines.Buffer(nil, 1<<20)
	for lines.Scan() {
		line := lines.Text()
		value, err := strconv.Unquote(line)
		switch {
		case line == "strings":
			texts, inTexts = nil, true
		case line == "regexps":
			inTexts = false
		case err != nil:
		case inTexts:
			texts = append(texts, value)
		default:
			if count++; count%every == 0 {
				cases = append(cases, testCase{value, texts})
			}
		}
	}
	return cases
}
