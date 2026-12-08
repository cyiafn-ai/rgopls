// Command gofixtures records what go/build/constraint makes of many
// lines, one tab-separated record per line, for the tests in src/tests.rs
// to compare with.
//
//	cd crates/buildconstraint/tools/gofixtures
//	GOTOOLCHAIN=go1.27.0 go run . -seeds > ../../src/seeds.tsv
//	GOTOOLCHAIN=go1.27.0 go run . > /tmp/constraint.tsv
//	BUILDCONSTRAINT_FIXTURES=/tmp/constraint.tsv cargo test --release -p buildconstraint fixtures
//
// A record is an input and Go's answer, each quoted by strconv.Quote.
//
// An input is one line for constraint.Parse, or "&" and then several
// lines with a newline between them. The answer to several lines is the
// answer to the "&&" of their expressions, which is how gofmt joins the
// "// +build" lines of a file.
//
// An answer starts with IsGoBuild and IsPlusBuild. Then it has either the
// error, or the expression as it prints, its "// +build" lines, its Go
// version, and what Eval makes of it for four choices of tags with the
// tags Eval asked about. After an error it has "start" and the
// expression that Parse returns beside the error, if it returns one.
//
// The seeds are the string literals of the package's tests, each alone
// and after "//go:build " and "// +build ". Without -seeds the inputs
// are -n lines: random ones, and seeds after random edits.
package main

import (
	"bufio"
	"errors"
	"flag"
	"fmt"
	"go/ast"
	"go/build/constraint"
	"go/parser"
	"go/token"
	"math/rand"
	"os"
	"path/filepath"
	"runtime"
	"strconv"
	"strings"
)

func describe(x constraint.Expr) string {
	var out strings.Builder
	fmt.Fprintf(&out, "expr %s\n", x)
	lines, err := constraint.PlusBuildLines(x)
	if err != nil {
		fmt.Fprintf(&out, "lines error %v\n", err)
	} else {
		fmt.Fprintf(&out, "lines %q\n", lines)
	}
	fmt.Fprintf(&out, "version %q\n", constraint.GoVersion(x))
	for choice := range 4 {
		var asked []string
		holds := x.Eval(func(tag string) bool {
			asked = append(asked, tag)
			return (len(tag)+int(tag[0])+choice)%2 == 0 || choice == 3 && strings.HasPrefix(tag, "go")
		})
		fmt.Fprintf(&out, "eval %v", holds)
		if choice == 0 {
			fmt.Fprintf(&out, " %q", asked)
		}
		out.WriteString("\n")
	}
	return out.String()
}

func failure(err error) string {
	var syntax *constraint.SyntaxError
	if errors.As(err, &syntax) {
		return fmt.Sprintf("syntax error at %d: %s\n", syntax.Offset, syntax.Err)
	}
	return fmt.Sprintf("error: %v\n", err)
}

func answer(input string) string {
	if rest, ok := strings.CutPrefix(input, "&"); ok {
		var all constraint.Expr
		for _, line := range strings.Split(rest, "\n") {
			x, err := constraint.Parse(line)
			if err != nil {
				return failure(err)
			}
			if all == nil {
				all = x
			} else {
				all = &constraint.AndExpr{X: all, Y: x}
			}
		}
		return describe(all)
	}
	head := fmt.Sprintf("%v %v\n", constraint.IsGoBuild(input), constraint.IsPlusBuild(input))
	x, err := constraint.Parse(input)
	if err != nil {
		if x != nil {
			// Parse returns the expression that an unexpected token
			// follows, and gofmt goes by it.
			return head + failure(err) + "start " + x.String() + "\n"
		}
		return head + failure(err)
	}
	return head + describe(x)
}

func check(err error) {
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}

// literals returns the string literals of the package's test files.
func literals() []string {
	dir := filepath.Join(runtime.GOROOT(), "src", "go", "build", "constraint")
	var found []string
	for _, name := range []string{"expr_test.go", "vers_test.go"} {
		file, err := parser.ParseFile(token.NewFileSet(), filepath.Join(dir, name), nil, 0)
		check(err)
		ast.Inspect(file, func(n ast.Node) bool {
			if lit, ok := n.(*ast.BasicLit); ok && lit.Kind == token.STRING {
				s, err := strconv.Unquote(lit.Value)
				check(err)
				found = append(found, s)
			}
			return true
		})
	}
	if len(found) < 150 {
		check(fmt.Errorf("only %d string literals in the tests", len(found)))
	}
	return found
}

// Two characters that Go counts as white space and that are not ASCII.
var (
	nbsp = string(rune(0xa0))
	emsp = string(rune(0x2003))
)

// more are lines that the tests of the package do not have: the edges
// of what splits a line, the size limits, and tags with versions.
var more = []string{
	"//go:build", "//go:build\n", "//go:build \n", "//go:build\tx", "//go:buildx", " //go:build x", "//go:build x\ny",
	"//go:build x\n\n", "//go:build" + nbsp + "x", "//go:build x" + nbsp, "//go:build x //comment",
	"//+build", "// +build", "//\t+build\ta", "//  +build  a  b,c  ", "// +buildx", "// +build\n", "// +build a\n", "// + build a",
	"// +build !", "// +build !!a", "// +build a,,b", "// +build ,", "// +build !a,!b !c", "// +build a.b_c,é", "// +build a-b",
	"// +build " + nbsp + "a" + emsp + "b", "//go:build a" + emsp + "&& b",
	"//go:build go1", "//go:build go1.18", "//go:build go1.18 && go1.20", "//go:build go1.18 || go1.20", "//go:build !go1.18",
	"//go:build !(go1.18 || !go1.20)", "//go:build !!go1.18", "//go:build xgo1.21", "//go:build go1.x", "//go:build go1.",
	"//go:build go1.0", "//go:build go1.007", "//go:build go1.99999999999999999999", "//go:build go1.1.2", "//go:build go1.go1.5",
	"//go:build linux && go1.18 || windows && go1.20", "//go:build !(linux && !go1.18)", "//go:build go1.٣",
	"//go:build (a || b) && (c || d)", "//go:build !(a && b) && !(c || d)", "//go:build a && (b || (c && (d || e)))",
	"//go:build (a && b) || (c && d)", "//go:build !(!a)", "//go:build !(!(a || b))", "//go:build ((a))", "//go:build (a",
	"//go:build a)", "//go:build ()", "//go:build (", "//go:build a &&", "//go:build && a", "//go:build a & b", "//go:build a |",
	"//go:build a b", "//go:build !", "//go:build !!a", "//go:build ! a", "//go:build a\xffb", "//go:build \xff", "//go:build a@b",
	"//go:build ((a) || (", "//go:build (a || (b &&", "//go:build (!", "//go:build (a b)", "//go:build é.1_x",
	"//go:build a && b c", "//go:build a || b )", "//go:build (a) !b", "//go:build !a (", "//go:build !(x || y) && f(x)",
	"//go:build a || b && c d || e", "//go:build a (b", "//go:build a b &", "//go:build a b@",
	"&// +build a\n// +build b", "&// +build a b\n// +build c d", "&// +build a,b c\n// +build !d", "&//go:build a || b\n// +build c",
	"&// +build a\n// +build b\n// +build c\n// +build d", "&// +build a b\n//go:build (c && d) || e", "&// +build a\nnot one",
	"&// +build go1.5\n// +build go1.7 go1.6", "&//go:build !(a || b)\n//go:build !(c && d)",
	"//go:buildx ", "//go:buildx\t", "// +buildx ", "//go:build a\t&&\tb", "//go:build a\r&& b", "//go:build\ta\t",
	"//go:build go1.300", "//go:build go1.9223372036854775807", "//go:build go1.9223372036854775808",
}

func seeds() []string {
	var all []string
	for _, lit := range literals() {
		all = append(all, lit, "//go:build "+lit, "// +build "+lit)
	}
	all = append(all, more...)
	for _, n := range []int{99, 100, 101, 102} {
		all = append(all, "// +build "+strings.Repeat("a,", n)+"a", "// +build "+strings.Repeat("a ", n)+"a")
	}
	for _, n := range []int{999, 1000} {
		all = append(all,
			"//go:build "+strings.Repeat("a && ", n)+"a",
			"//go:build "+strings.Repeat("(", n)+"a"+strings.Repeat(")", n),
			"//go:build "+strings.Repeat("!(", n)+"a"+strings.Repeat(")", n))
	}
	return all
}

var pieces = []string{
	"a", "b", "linux", "go1.18", "go1.5", "go1", "ignore", "é", "x.y_z", "1", "cgo",
	" && ", " || ", "&&", "||", "!", "(", ")", "(", ")", " ", " ", ",", ",", "&", "|", "\t", "!!", "\xff", "@", "\n",
}

var heads = []string{
	"//go:build ", "//go:build ", "//go:build ", "// +build ", "// +build ", "// +build ", "//+build ", "//go:build",
	"//go:build\t", "//  +build\t", "// +build", "//go:buildx ", " //go:build ", "//", "",
}

func random(r *rand.Rand, seeds []string) string {
	pick := func(from []string) string { return from[r.Intn(len(from))] }
	line := func() string {
		if r.Intn(3) == 0 {
			// A seed after a few edits.
			out := []byte(pick(seeds))
			for range 1 + r.Intn(3) {
				at := r.Intn(len(out) + 1)
				switch r.Intn(3) {
				case 0:
					out = append(out[:at:at], append([]byte(pick(pieces)), out[at:]...)...)
				case 1:
					if at < len(out) {
						out = append(out[:at:at], out[at+1:]...)
					}
				case 2:
					if at < len(out) {
						out[at] = pick(pieces)[0]
					}
				}
			}
			return strings.TrimPrefix(string(out), "&")
		}
		var out strings.Builder
		out.WriteString(pick(heads))
		for range r.Intn(12) {
			out.WriteString(pick(pieces))
		}
		return out.String()
	}
	if r.Intn(5) > 0 {
		return line()
	}
	lines := []string{line()}
	for range 1 + r.Intn(3) {
		lines = append(lines, strings.ReplaceAll(line(), "\n", ""))
	}
	return "&" + strings.Join(lines, "\n")
}

func main() {
	onlySeeds := flag.Bool("seeds", false, "record the seeds")
	n := flag.Int("n", 300000, "how many random lines to record")
	seed := flag.Int64("seed", 1, "the seed of the random lines")
	flag.Parse()
	out := bufio.NewWriter(os.Stdout)
	defer out.Flush()
	record := func(input string) {
		fmt.Fprintf(out, "%s\t%s\n", strconv.Quote(input), strconv.Quote(answer(input)))
	}
	all := seeds()
	if *onlySeeds {
		for _, input := range all {
			record(input)
		}
		return
	}
	r := rand.New(rand.NewSource(*seed))
	for range *n {
		record(random(r, all))
	}
}
