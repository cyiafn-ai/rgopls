package main

import (
	"bufio"
	"context"
	"fmt"
	"go/types"
	"math/rand"
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"sort"
	"strconv"
	"strings"

	"golang.org/x/tools/go/packages"
	"golang.org/x/tools/internal/packagesinternal"
	"golang.org/x/tools/internal/typesinternal"
)

// A said is what the go command of a listing prints for the words
// that stand after "--" on its command line: the patterns of go list.
type said struct {
	words string
	reply
}

// A listing is one call of packages.Load, as gopls calls it, against
// a go command that says what it is told to.
type listing struct {
	// The patterns of the load. $WS stands for the directory it
	// runs in.
	query []string
	// The files that exist below that directory.
	files []string
	// The files with a text that is not saved, by their paths.
	unsaved []string
	// The build flags.
	flags []string
	// Whether the load has two answers: the recorder then loads it
	// until it saw both.
	sways bool
	// What the command says of its release and of the sizes of
	// types.
	tags, sizes reply
	// What it says to go env -json GOMOD GOPATH, to go list -m -json
	// all and to go list -m -json.
	env, all, main reply
	// What it lists, by the words it is asked for, and for other
	// words.
	asked []said
	other reply
}

// say is the commands of a script that give r, with $WS in what it
// prints for the directory of the load.
func (r reply) say() string {
	end := fmt.Sprintf("exit %d", r.code)
	if r.kill != 0 {
		end = fmt.Sprintf("kill -%d $$", r.kill)
	}
	out := strings.ReplaceAll(shell(r.out), workspace, `'"$WS"'`)
	err := strings.ReplaceAll(shell(r.err), workspace, `'"$WS"'`)
	return fmt.Sprintf("printf '%%s' %s; printf '%%s' %s >&2; %s", out, err, end)
}

// script is the go command of l as a shell script. It writes down
// what it is started with in the file golog beside the directory of
// the load, one line for a start with tabs between the arguments,
// but not the question for the sizes of types, which go/packages asks
// while it asks the others.
func (l listing) script() string {
	var b strings.Builder
	b.WriteString(`#!/bin/sh
WS=$(cd "${0%/*}/../ws" && pwd)
tab=$(printf '\t')
key=
past=
line=
for arg in "$@"; do
case "$arg" in -overlay=*) arg=-overlay ;; esac
line="$line$tab$arg"
if [ -n "$past" ]; then key="$key $arg"; fi
case "$arg" in --) past=1 ;; esac
done
case " $* " in
*"{{context.GOARCH}} {{context.Compiler}}"*) ` + l.sizes.say() + ` ;;
esac
printf '%s\n' "$line" >> "$WS/../golog"
case " $* " in
*"{{context.ReleaseTags}}"*) ` + l.tags.say() + ` ;;
" env -json GOMOD GOPATH ") ` + l.env.say() + ` ;;
*" -m -json all ") ` + l.all.say() + ` ;;
*" -m -json ") ` + l.main.say() + ` ;;
esac
case "$key" in
`)
	for _, s := range l.asked {
		pattern := strings.ReplaceAll(shell(" "+s.words), workspace, `'"$WS"'`)
		b.WriteString(pattern + ") " + s.say() + " ;;\n")
	}
	b.WriteString("*) " + l.other.say() + " ;;\nesac\n")
	return b.String()
}

// input is l as the input of a record: the query, the files, the
// unsaved files and the build flags, each on a line with unit
// separators between, and then the script.
func (l listing) input() string {
	join := func(words []string) string { return strings.Join(words, "\x1f") + "\n" }
	return join(l.query) + join(l.files) + join(l.unsaved) + join(l.flags) + l.script()
}

// loadConfig is how gopls asks go/packages for the packages of the
// directory dir, with env for the go command.
func loadConfig(dir string, env []string) *packages.Config {
	cfg := &packages.Config{
		Context: context.Background(),
		Dir:     dir,
		Env:     env,
		Mode: packages.NeedName | packages.NeedFiles | packages.NeedCompiledGoFiles |
			packages.NeedImports | packages.NeedDeps | packages.NeedTypesSizes |
			packages.NeedModule | packages.NeedEmbedFiles |
			packages.LoadMode(packagesinternal.DepsErrors) | packages.NeedForTest,
		Tests: true,
	}
	if typesinternal.SetUsesCgo(&types.Config{}) {
		cfg.Mode |= packages.LoadMode(packagesinternal.TypecheckCgo)
	}
	return cfg
}

// address is what Go prints for a pointer, which is another one in
// every run.
var address = regexp.MustCompile(`0x[0-9a-f]+`)

// load loads l in the directory ws of home, which it returns after
// what packages.Load gave.
func (l listing) load(home string) ([]*packages.Package, error, string) {
	ws := filepath.Join(home, "ws")
	bin := filepath.Join(home, "bin")
	must(os.RemoveAll(ws))
	must(os.RemoveAll(filepath.Join(home, "golog")))
	must(os.MkdirAll(ws, 0o755))
	must(os.MkdirAll(bin, 0o755))
	for _, file := range l.files {
		path := filepath.Join(ws, file)
		must(os.MkdirAll(filepath.Dir(path), 0o755))
		must(os.WriteFile(path, nil, 0o644))
	}
	// A new file under a new name: a script that is still open for
	// writing cannot be started.
	must(os.WriteFile(filepath.Join(bin, "go.new"), []byte(l.script()), 0o755))
	must(os.Rename(filepath.Join(bin, "go.new"), filepath.Join(bin, "go")))
	here := func(text string) string { return strings.ReplaceAll(text, workspace, ws) }
	overlay := map[string][]byte{}
	for _, path := range l.unsaved {
		overlay[here(path)] = []byte("package unsaved\n")
	}
	cfg := loadConfig(ws, []string{"PATH=" + bin, "HOME=" + home})
	cfg.Overlay, cfg.BuildFlags = overlay, l.flags
	query := make([]string, len(l.query))
	for i, word := range l.query {
		query[i] = here(word)
	}
	pkgs, err := packages.Load(cfg, query...)
	return pkgs, err, ws
}

// failure is the error of a load as text, with the address Go prints
// for a pointer made the same in every run.
func failure(err error) string {
	return address.ReplaceAllString(err.Error(), "0xc000000000")
}

// run loads l in the directory ws of home and returns what came of
// it: "E" and the error, or the packages, and then what the command
// was started with.
func (l listing) run(home string) string {
	pkgs, err, ws := l.load(home)
	var out string
	if err != nil {
		out = "E " + failure(err)
	} else {
		out = loaded(pkgs)
	}
	log, _ := os.ReadFile(filepath.Join(home, "golog"))
	return strings.ReplaceAll(out+"\nL\n"+string(log), ws, workspace)
}

// quotes is words as Go strings with spaces between.
func quotes(words []string) string {
	quoted := make([]string, len(words))
	for i, word := range words {
		quoted[i] = strconv.Quote(word)
	}
	return strings.Join(quoted, " ")
}

// moduleText is m as the fields gopls reads, or "-" for none.
func moduleText(m *packages.Module) string {
	if m == nil {
		return "-"
	}
	return "{" + quotes([]string{m.Path, m.Version, m.Dir, m.GoMod, m.GoVersion}) + " " + moduleText(m.Replace) + "}"
}

// loaded is pkgs, what packages.Load returned, as text: a line "R"
// with the IDs, and a line "P" for each package that can be reached,
// in the order they are first met from the first on, the imports of
// one in the order of their paths.
func loaded(pkgs []*packages.Package) string {
	var lines []string
	ids := make([]string, len(pkgs))
	for i, pkg := range pkgs {
		ids[i] = pkg.ID
	}
	lines = append(lines, "R "+quotes(ids))
	seen := map[*packages.Package]bool{}
	queue := append([]*packages.Package(nil), pkgs...)
	for len(queue) > 0 {
		pkg := queue[0]
		queue = queue[1:]
		if seen[pkg] {
			continue
		}
		seen[pkg] = true
		var b strings.Builder
		fmt.Fprintf(&b, "P %s sizes=%v", quotes([]string{pkg.ID, pkg.Name, pkg.PkgPath, pkg.Dir, pkg.ForTest}), pkg.TypesSizes != nil)
		for _, files := range [][]string{pkg.GoFiles, pkg.CompiledGoFiles, pkg.OtherFiles, pkg.EmbedFiles, pkg.IgnoredFiles} {
			fmt.Fprintf(&b, " [%s]", quotes(files))
		}
		b.WriteString(" errors[")
		for _, e := range pkg.Errors {
			fmt.Fprintf(&b, "%d %s;", e.Kind, quotes([]string{e.Pos, e.Msg}))
		}
		b.WriteString("] deps[")
		for _, e := range packagesinternal.GetDepsErrors(pkg) {
			fmt.Fprintf(&b, "%s [%s];", quotes([]string{e.Pos, e.Err}), quotes(e.ImportStack))
		}
		b.WriteString("] " + moduleText(pkg.Module) + " imports[")
		paths := make([]string, 0, len(pkg.Imports))
		for path := range pkg.Imports {
			paths = append(paths, path)
		}
		sort.Strings(paths)
		for _, path := range paths {
			to := pkg.Imports[path]
			fmt.Fprintf(&b, "%s;", quotes([]string{path, to.ID}))
			queue = append(queue, to)
		}
		b.WriteString("]")
		lines = append(lines, b.String())
	}
	return strings.Join(lines, "\n")
}

func must(err error) {
	if err != nil {
		panic(err)
	}
}

// The answers of a go command of today, and the words gopls asks a
// folder for.
var (
	everything = []string{"./..."}
	noModule   = reply{out: `{"GOMOD":"","GOPATH":"$WS/gp"}`}
	inModule   = reply{out: `{"GOMOD":"$WS/go.mod","GOPATH":"$WS/gp"}`}
	oneModule  = reply{out: `{"Path":"m","Main":true,"Dir":"$WS","GoMod":"$WS/go.mod","GoVersion":"1.27"}`}
	failing    = reply{err: "go: failing\n", code: 1}
)

// lists is a listing of the query q against a command that lists out
// for every pattern.
func lists(out string, q ...string) listing {
	return listing{
		query: q, tags: goodTags, sizes: goodSizes,
		env: inModule, all: oneModule, main: oneModule,
		other: reply{out: out},
	}
}

// recordListed writes what packages.Load makes of the seeds and of n
// listings more. A listing whose result is not the same three times
// over has a cycle of imports that Go walks in the order of a map:
// its record has every answer that was seen, in their order as
// texts, with a line "or" between two. Go starts a walk over a map
// of two at the second entry once in eight times, so a seed that
// sways is loaded until the other answer shows.
func recordListed(out *bufio.Writer, n int) {
	home, err := os.MkdirTemp("", "rgopls-listed")
	must(err)
	defer os.RemoveAll(home)
	// The process looks for the go command in its own PATH.
	must(os.Setenv("PATH", filepath.Join(home, "bin")))
	cases := listedSeeds()
	rng := rand.New(rand.NewSource(1))
	for i := 0; i < n; i++ {
		cases = append(cases, randomListing(rng))
	}
	unsteady := 0
	for _, l := range cases {
		answers := []string{l.run(home)}
		tries := 2
		if l.sways {
			tries = 200
		}
		for ; tries > 0 && !(l.sways && len(answers) > 1); tries-- {
			again := l.run(home)
			if !slices.Contains(answers, again) {
				// An answer that changes: see what else it can be.
				answers = append(answers, again)
				tries = max(tries, 8)
			}
		}
		if len(answers) > 1 {
			unsteady++
		}
		slices.Sort(answers)
		fmt.Fprintf(out, "%s\t%s\n", strconv.Quote(l.input()), strconv.Quote(strings.Join(answers, "\nor\n")))
	}
	fmt.Fprintf(os.Stderr, "%d listings with an answer that changes\n", unsteady)
}
