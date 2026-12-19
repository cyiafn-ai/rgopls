// Command dump asks gopls itself what it does with command lines, for the
// tests of crates/rgopls to compare with. record.sh builds it inside a copy
// of the gopls module, because it needs gopls's internal/cmd package, and
// says how to run it.
//
// With -table=commands or -table=flags it prints the Rust source of
// src/cli/table: every command gopls has, with its help text and flags.
// With -table=methods it prints src/serve/table/methods.rs: every method
// gopls's server dispatches, read from the source under -src. With
// -table=modules it prints src/version/modules.rs: what the binary
// named by -gopls says it was built from.
//
// With -sessions=N it records what the gopls binary does as a server:
// the seed sessions and N more built at random. -about=NAME keeps the
// seeds to one group of them, which is one file of the gate. A record
// is the steps an editor takes, each with the number of messages gopls
// sent after it, and those messages with the exit code and the standard
// error.
//
// With -settings=N it records what gopls's Options.Set makes of the
// settings an editor sends: see settings.go. A record is a JSON array
// of values for Set and what gopls shows and stores for them. With
// -table=defaults it prints the options gopls starts with.
//
// Otherwise it records what gopls makes of argument lists: the seeds, and
// 30,000 lists built at random. Half of those look like a command line,
// a sixth are one duration for a flag, and the rest are command names,
// flags and other words in any order. With -seeds it records the seeds
// alone. A record is the list, each argument quoted, and the answer,
// both quoted again by strconv.Quote. Where gopls would
// run a command, the answer is "run", the command, the flags set and the
// arguments left, and nothing is run. Otherwise it is the exit code and
// what the real binary named by -gopls printed. The version command is
// run for real, because it only prints: see runs. One list in ten is
// a command line for it.
package main

import (
	"bufio"
	"bytes"
	"errors"
	"flag"
	"fmt"
	"math/rand"
	"os"
	"os/exec"
	"regexp"
	"strconv"
	"strings"
	"sync"

	"golang.org/x/tools/gopls/internal/cmd"
)

// seeds are argument lists, one a line, words split at spaces.
var seeds = []string{
	"", "-h", "-help", "--help", "-v -h", "-vv -h", "help", "help serve", "help remote", "help remote sessions",
	"help remote nonesuch", "help nonesuch", "help help", "help -h", "help serve extra", "-v help", "serve -h",
	"serve", "serve -rpc.trace", "-rpc.trace", "-rpc.trace serve", "serve -debug=localhost:6060", "-v serve",
	"-v -rpc.trace serve -listen=:1", "-listen.timeout=5s", "-listen.timeout=1h2m3.5s serve", "-listen.timeout=abc",
	"-listen.timeout", "-listen.timeout=", "-listen.timeout=5", "-listen.timeout=-1.5h", "-listen.timeout=0",
	"-remote.listen.timeout=90s version", "-remote.listen.timeout=1ns version", "-remote.listen.timeout=1us2ms",
	"-v=false", "-v=maybe", "-v=T -vv=0 version", "-verbose -veryverbose version", "--v version", "---v", "-", "--",
	"-- serve", "-- version -json", "-- nosuch", "serve --", "serve -- -h", "version -- -h", "version", "version -json",
	"version -json=false", "version -json=x", "version -x", "version extra", "-json version", "-x", "-x=1", "-=x", "--=",
	"nosuch", "nosuch -h", "-h nosuch", "bug", "-remote", "-remote=x version", "-remote x version", "-otel", "-otel= help",
	"-profile.cpu=x -profile.mem y api-json", "format -w -d a.go", "format -write=true -l", "-w format", "-d format a.go",
	"format -preserve=no", "codeaction -kind=a,b -exec -title x a.go", "codeaction -kind", "-kind=x codeaction",
	"check -severity=hint a.go", "check -severity", "-severity=x check", "definition -json -markdown a.go:1:2",
	"-markdown definition", "remote", "remote sessions", "remote debug", "remote debug localhost:1", "remote -h",
	"remote sessions -h", "remote debug -h", "remote nosuch", "remote sessions -x", "remote -x sessions",
	"-v remote sessions", "remote -v sessions", "remote sessions -v", "mcp -instructions", "mcp -h", "stats -anon",
	"vulncheck -h", "-v vulncheck -h", "vulncheck ./...", "licenses -h", "api-json -h", "workspace_symbol -matcher=fuzzy x",
	"references -d a.go:1:1", "links -json a.go", "execute -d cmd", "imports -l a.go", "rename -w a.go:1:1 x",
	"codelens -exec a.go", "-rpc.trace version", "-rpc.trace=false version", "-mode=x -logfile=auto serve",
	"serve -mcp.listen=:0 -listen.timeout=1m", "-debug", "-logfile", "serve x", "-h=false version", "-help=0 version",
	"-h=x", "version -h=false", "help -x", "semtok -h a.go", "-vv=true -h", "-profile.trace=t remote",
	"-otel=x -v=0 -remote.listen.timeout=0 help", "-remote.listen.timeout=1.5h -vv help", "-otel=x help serve",
	"-listen.timeout=1.5us", "-listen.timeout=.5ms.5s", "-listen.timeout=9223372036854775807ns",
	"-listen.timeout=9223372036854775808ns", "-listen.timeout=2562047h47m16.854775807s", "-listen.timeout=-0",
	"-listen.timeout=+1m", "-listen.timeout=1", "-listen.timeout=.s", "-listen.timeout=1.s", "-listen.timeout=1d",
	"-listen.timeout=-9223372036854775808ns", "-listen.timeout=9223372036854775808ns9223372036854775808ns",
	"-listen.timeout=1\u00b5s", "-listen.timeout=1\u03bcs", "-listen.timeout=-1.5us", "-listen.timeout=1us500ns",
	"-listen.timeout=0.9223372036854775808h", "-listen.timeout=.000000000000000000001h", "-listen.timeout=1h1m1.001s",
	"-listen.timeout=59m59.999999999s", "-listen.timeout=100h", "-listen.timeout=61s", "-listen.timeout=1000ns",
	"-listen.timeout=999ns", "-listen.timeout=1.0010ms", "-listen.timeout=.0000000015s", "-listen.timeout=0.9ns", "-listen.timeout=+3596592.713349414m", "-listen.timeout=999999999ns", "-listen.timeout=1s1ns",
	"version -", "version -=x", "version ---x", "version --", "-v -verbose=false version", "-verbose=0 -v version",
	"-v=false -v -h", "-vv=false -v=1 -h", "-otel=a -otel=b help", "-v help serve", "-vv help remote sessions",
	"-listen=:1 mcp", "-rpc.trace mcp", "-logfile=x mcp -h", "mcp -listen=:1 -rpc.trace", "-debug=:1 mcp",
	"remote -x", "remote sessions extra", "remote debug -v", "help remote sessions extra", "-remote=a remote -remote=b",
	"-v version", "-vv version", "-vv version -json", "-v=false -vv version a b", "-v -vv=false version", "-veryverbose=0 -vv version",
	"-profile.cpu=x version", "-profile.cpu= version", "-profile.cpu= -profile.mem=m -v version", "-profile.trace=t version -json",
	"-profile.alloc=a version", "-profile.block=b version", "-otel=x version", "-otel=x -remote=auto -remote.debug=d -remote.logfile=l -v version",
	"version -json=true -json=false", "version -json=0 --json", "-v version -- -json", "-v=1 version -json=F extra",
}

// words are what a list built at random is made of, besides the names
// and flags of the commands.
var words = []string{
	"-h", "-help", "--help", "-h=false", "--", "-", "-x", "--x=1", "-=", "---v", "nosuch", "a.go", "a.go:1:2", "x",
	"=", "true", "false", "5s", "abc", "1h2m3.5s", "-1", "0", "help", "-v=maybe", "-json=x", "-listen.timeout=abc",
}

func main() {
	table := flag.String("table", "", "print this file of src/cli/table: commands or flags")
	gopls := flag.String("gopls", "", "the gopls binary to run")
	only := flag.Bool("seeds", false, "record the seeds alone")
	played := flag.Int("sessions", -1, "record the seed sessions and this many more, instead of argument lists")
	folders := flag.String("files", "", "write the files of the folders refs, far and moves below this directory, for the tests that read them there, instead of recording")
	about := flag.String("about", "", "with -sessions, record the seed sessions of this group alone, one of those in seedGroups")
	src := flag.String("src", "", "the copy of the gopls module, for -table=methods and -settings")
	set := flag.Int("settings", -1, "record what Options.Set does with the seeds and this many more inputs, instead of argument lists")
	altered := flag.Int("changes", -1, "record whether gopls takes the options of a folder for changed, for the seeds and this many more changes of settings, instead of argument lists")
	chosen := flag.Int("views", -1, "record the views gopls chooses for the seed cases and this many more, instead of argument lists")
	judged := flag.Int("constraints", -1, "record the build constraints gopls reads off the seed files and this many more, instead of argument lists")
	listedMore := flag.Int("listed", -1, "record what packages.Load makes of the seed loads and of this many more, against a go command that says what it is told to, instead of argument lists")
	graphs := flag.Int("graphs", -1, "record the package graphs gopls makes of the seed loads and of this many more, instead of argument lists")
	filters := flag.Int("filters", -1, "record what gopls's directory filters say of the seeds and of this many more, instead of argument lists")
	foldings := flag.Int("folding", -1, "record what gopls folds in the seed files and in this many edited files of the gopls module in -src, instead of argument lists")
	selections := flag.Int("selection", -1, "record what gopls answers for selection ranges in the seed files and in this many edited files of the gopls module in -src, instead of argument lists")
	objectPaths := flag.Int("objectpath", -1, "record the paths objectpath.For gives the objects of the object path seed files and of this many edited files of the gopls module in -src, instead of argument lists")
	highlights := flag.Int("highlight", -1, "record what gopls highlights for selections in the highlight seed files and in this many edited files of the gopls module in -src, instead of argument lists")
	symbols := flag.Int("symbols", -1, "record the document symbols gopls finds in the symbol seed files and in this many edited files of the gopls module in -src, instead of argument lists")
	mendeds := flag.Int("mended", -1, "record what gopls's parse makes of the mended seed files and of this many edited files of the gopls module in -src, instead of argument lists")
	enclosings := flag.Int("enclosing", -1, "record the paths astutil.PathEnclosingInterval finds in the seed files and in this many edited files of the gopls module in -src, instead of argument lists")
	stdlibTable := flag.Bool("stdlib", false, "write x/tools' manifest of the standard library, instead of argument lists")
	importFixes := flag.Int("importfix", -1, "record the edits gopls's ComputeImportFixEdits gives for an added import in the seed files and in this many more, instead of argument lists")
	timed := flag.Bool("bench", false, "time the choice of views on the cases of examples/views.rs and a load of packages on those of examples/load.rs, instead of recording")
	flag.Parse()
	if *timed {
		bench()
		return
	}
	out := bufio.NewWriter(os.Stdout)
	defer out.Flush()
	if *chosen >= 0 {
		views(out, *chosen)
		return
	}
	if *listedMore >= 0 {
		recordListed(out, *listedMore)
		return
	}
	if *graphs >= 0 {
		recordGraphs(out, *graphs)
		return
	}
	if *filters >= 0 {
		recordFilters(out, *filters)
		return
	}
	if *foldings >= 0 {
		recordFolding(out, *src, *foldings)
		return
	}
	if *selections >= 0 {
		recordSelection(out, "selection", *src, *selections)
		return
	}
	if *symbols >= 0 {
		recordSymbols(out, *src, *symbols)
		return
	}
	if *importFixes >= 0 {
		recordImportFixes(out, *importFixes)
		return
	}
	if *stdlibTable {
		writeStdlib(out)
		return
	}
	if *objectPaths >= 0 {
		recordObjectPaths(out, *src, *objectPaths)
		return
	}
	if *highlights >= 0 {
		recordHighlight(out, *src, *highlights)
		return
	}
	if *mendeds >= 0 {
		recordMended(out, *src, *mendeds)
		return
	}
	if *enclosings >= 0 {
		recordSelection(out, "enclosing", *src, *enclosings)
		return
	}
	if *judged >= 0 {
		constraints(out, *judged)
		return
	}
	if *table == "hosts" {
		printHosts(out)
		return
	}
	if *table == "defaults" {
		printDefaults(out)
		return
	}
	if *altered >= 0 {
		recordChanges(out, *src, *altered)
		return
	}
	if *set >= 0 {
		recordSettings(out, *src, *set)
		return
	}
	if *table == "methods" {
		printMethods(out, *src)
		return
	}
	if *table == "modules" {
		printModules(out, *gopls)
		return
	}
	if *folders != "" {
		writeRefsFiles(*folders)
		return
	}
	if *played >= 0 {
		sessions(out, *gopls, *about, *played)
		return
	}
	root := cmd.Describe(false)
	if *table != "" {
		printTable(out, *table, root)
		return
	}
	var lists [][]string
	for _, seed := range seeds {
		lists = append(lists, strings.Fields(seed))
	}
	if !*only {
		all := vocabulary(root, words)
		rng := rand.New(rand.NewSource(1))
		for n := 0; n < 30000; n++ {
			if n%10 == 3 {
				lists = append(lists, versioned(rng))
				continue
			}
			if n%2 == 1 {
				lists = append(lists, shaped(rng, root))
				continue
			}
			if n%6 == 0 {
				lists = append(lists, []string{"-listen.timeout=" + duration(rng)})
				continue
			}
			list := make([]string, rng.Intn(6))
			for i := range list {
				list[i] = all[rng.Intn(len(all))]
			}
			lists = append(lists, list)
		}
	}
	dir, err := os.MkdirTemp("", "rgopls-cli")
	if err != nil {
		panic(err)
	}
	defer os.RemoveAll(dir)
	answers := make([]string, len(lists))
	var wg sync.WaitGroup
	next := make(chan int)
	for worker := 0; worker < 8; worker++ {
		wg.Add(1)
		go func() {
			defer wg.Done()
			for i := range next {
				answers[i] = answer(*gopls, dir, lists[i])
			}
		}()
	}
	for i := range lists {
		next <- i
	}
	close(next)
	wg.Wait()
	for i, list := range lists {
		fmt.Fprintf(out, "%s\t%s\n", strconv.Quote(quoted(list)), strconv.Quote(answers[i]))
	}
}

// quoted writes each word quoted, with spaces between.
func quoted(list []string) string {
	parts := make([]string, len(list))
	for i, word := range list {
		parts[i] = strconv.Quote(word)
	}
	return strings.Join(parts, " ")
}

// flagWords are the flags of c, bare and with values.
func flagWords(c cmd.CommandInfo) []string {
	var words []string
	for _, f := range c.Flags {
		for _, name := range f.Names {
			words = append(words, "-"+name, "-"+name+"=x", "-"+name+"=true", "--"+name+"=1m")
		}
	}
	return words
}

// vocabulary adds to words the name of every command under root and its
// flags.
func vocabulary(root cmd.CommandInfo, words []string) []string {
	words = append(words, flagWords(root)...)
	for _, c := range root.Children {
		words = append(words, c.Name, c.Name)
		words = vocabulary(c, words)
	}
	return words
}

// shaped builds a list that looks like a command line: flags of the root
// or of serve, a command, perhaps a command under it, then that command's
// own flags, help flags and other words. Lists drawn word by word from
// the whole vocabulary seldom get as far as a command's flags.
func shaped(rng *rand.Rand, root cmd.CommandInfo) []string {
	var list []string
	pick := func(from []string, most int) { list = picked(rng, list, from, most) }
	early := append(flagWords(root), flagWords(root.Children[0])...)
	pick(append(early, "-h", "-help", "--", "-v", "-vv", "-v=false"), 2)
	c := root.Children[rng.Intn(len(root.Children))]
	list = append(list, c.Name)
	for len(c.Children) > 0 && rng.Intn(5) > 0 {
		pick(append(flagWords(c), "-h", "-v", "-x"), 1)
		c = c.Children[rng.Intn(len(c.Children))]
		list = append(list, c.Name)
	}
	own := append(flagWords(c), "-h", "-help", "-h", "--", "-v", "-x", "a.go", "remote", "sessions", "serve", "nosuch")
	pick(append(own, flagWords(root)...), 3)
	return list
}

// picked adds up to most words of from to list.
func picked(rng *rand.Rand, list, from []string, most int) []string {
	for n := rng.Intn(most + 1); n > 0; n-- {
		list = append(list, from[rng.Intn(len(from))])
	}
	return list
}

// versionEarly are flags of the root that the version command reads or
// passes over, and versionOwn its own flag and other words.
var (
	versionEarly = []string{
		"-v", "-vv", "-v=false", "-vv=0", "-verbose", "-veryverbose=true", "-v=1", "-remote=x", "-otel=x", "-remote.debug=d",
		"-remote.logfile=l", "-remote.listen.timeout=1m", "-profile.cpu=", "-profile.cpu=p", "-profile.mem=", "-profile.trace=t",
		"-profile.alloc=", "-profile.block=b", "-otel=",
	}
	versionOwn = []string{"-json", "-json", "-json=false", "-json=true", "--json", "-json=0", "-json=x", "a", "--", "-h", "-x", "-v", "extra"}
)

// versioned builds a command line for the version command.
func versioned(rng *rand.Rand) []string {
	list := picked(rng, nil, versionEarly, 4)
	return picked(rng, append(list, "version"), versionOwn, 3)
}

// runs reports whether the recorder lets gopls run the command of d:
// the version command, which only prints. With a -profile flag that
// names a file gopls would write a profile of itself there, so that is
// left as a command that would run.
func runs(d cmd.Decision) bool {
	for _, set := range d.Flags {
		if strings.HasPrefix(set, "-profile.") && !strings.HasSuffix(set, "=") {
			return false
		}
	}
	return d.Path == "gopls version"
}

// durationParts are what a duration built at random is made of.
var durationParts = []string{
	"0", "1", "5", "9", "12", "60", "999", "1000", "9223372036", "854775807", "854775808", "2562047", "00",
	".", ".", ".5", "h", "m", "s", "ms", "us", "\u00b5s", "\u03bcs", "ns", "h", "m", "s", "-", "+", "d", "e3",
	"9223372036854775807", "9223372036854775808", "18446744073709551616", "000000000000000000001", "1e9",
}

// units are the units of a duration.
var units = []string{"h", "m", "s", "ms", "us", "\u00b5s", "\u03bcs", "ns"}

// digits is n digits.
func digits(rng *rand.Rand, n int) string {
	text := make([]byte, n)
	for i := range text {
		text[i] = byte('0' + rng.Intn(10))
	}
	return string(text)
}

// duration is text that is a duration, or nearly one: three times in
// four a sign and up to three numbers with units, where a number has up
// to 7 digits, now and then up to 20, and perhaps a fraction of up to 21,
// and otherwise parts in any order.
func duration(rng *rand.Rand) string {
	var text strings.Builder
	if rng.Intn(4) == 0 {
		for n := 1 + rng.Intn(6); n > 0; n-- {
			text.WriteString(durationParts[rng.Intn(len(durationParts))])
		}
		return text.String()
	}
	text.WriteString([]string{"", "", "-", "+"}[rng.Intn(4)])
	for n := 1 + rng.Intn(3); n > 0; n-- {
		most := 8
		if rng.Intn(6) == 0 {
			most = 21
		}
		text.WriteString(digits(rng, rng.Intn(most)))
		if rng.Intn(2) == 0 {
			text.WriteString("." + digits(rng, rng.Intn(22)))
		}
		text.WriteString(units[rng.Intn(len(units))])
	}
	return text.String()
}

// notice is what gopls logs, with the time, when -profile.trace is set.
// The profiles are taken around the command, after everything recorded
// here, so the notice is left out.
var notice = regexp.MustCompile(`(?m)^\d{4}/\d\d/\d\d \d\d:\d\d:\d\d To view the trace, run:\n\$ go tool trace view .*\n`)

// answer is what gopls does with the arguments in list.
func answer(gopls, dir string, list []string) string {
	if d := cmd.Decide(list); d.Run && !runs(d) {
		return fmt.Sprintf("run %s\nflags %s\nargs %s", d.Path, quoted(d.Flags), quoted(d.Args))
	}
	var stdout, stderr bytes.Buffer
	run := exec.Command(gopls, list...)
	run.Dir, run.Env = dir, []string{"HOME=" + dir}
	run.Stdout, run.Stderr = &stdout, &stderr
	code := 0
	var exit *exec.ExitError
	if err := run.Run(); errors.As(err, &exit) {
		code = exit.ExitCode()
	} else if err != nil {
		panic(err)
	}
	return fmt.Sprintf("exit %d\nout %q\nerr %q", code, stdout.String(), notice.ReplaceAllString(stderr.String(), ""))
}

// kinds are the Rust names of the types that hold a flag's value.
var kinds = map[string]string{"boolValue": "Bool", "stringValue": "Text", "durationValue": "Duration"}

// printTable prints one of the two files of the command table.
func printTable(out *bufio.Writer, file string, root cmd.CommandInfo) {
	fmt.Fprint(out, "//! Written by `tools/gofixtures/record.sh` from gopls itself. Do not edit.\n\n")
	if file == "flags" {
		fmt.Fprint(out, "use super::super::command::{Flag, Kind};\n")
		printFlags(out, root)
		return
	}
	fmt.Fprint(out, "use super::super::command::Command;\nuse super::flags;\n\n")
	fmt.Fprint(out, "/// The command that runs when none is named.\npub const SERVE: Command = ")
	printCommand(out, root.Children[0])
	fmt.Fprint(out, ";\n\n/// The gopls command, with every command under it.\npub static ROOT: Command = ")
	printCommand(out, root)
	fmt.Fprint(out, ";\n\n/// The detail of the root command when `-v` is set.\npub const VERBOSE: &str = ")
	detail, _ := split(cmd.Describe(true).Detail)
	fmt.Fprintf(out, "%q;\n", detail)
}

// split cuts the help of the root command where its flags are listed.
func split(detail string) (string, string) {
	before, after, _ := strings.Cut(detail, "\nflags:\n")
	if after == "" {
		return detail, ""
	}
	return before + "\nflags:\n", after
}

// constant is the Rust name for path, the path of a command or the name
// of a flag.
func constant(path string) string {
	return strings.ToUpper(strings.NewReplacer(" ", "_", "-", "_", ".", "_").Replace(path))
}

// flagNames gives each distinct flag a Rust name, so that a flag several
// commands share is written once.
type flagNames struct {
	byFlag map[string]string
	taken  map[string]bool
	order  []cmd.FlagInfo
}

// name is the Rust name of f, made from its longest name.
func (n *flagNames) name(f cmd.FlagInfo) string {
	key := fmt.Sprintf("%q", f)
	if name, ok := n.byFlag[key]; ok {
		return name
	}
	base := constant(f.Names[len(f.Names)-1])
	name := base
	for i := 2; n.taken[name]; i++ {
		name = fmt.Sprintf("%s_%d", base, i)
	}
	n.byFlag[key], n.taken[name] = name, true
	n.order = append(n.order, f)
	return name
}

// collect names the flags of c and of every command under it.
func (n *flagNames) collect(c cmd.CommandInfo) {
	for _, f := range c.Flags {
		n.name(f)
	}
	for _, child := range c.Children {
		n.collect(child)
	}
}

func printFlags(out *bufio.Writer, root cmd.CommandInfo) {
	names := &flagNames{byFlag: map[string]string{}, taken: map[string]bool{}}
	names.collect(root)
	for _, f := range names.order {
		kind, ok := kinds[f.Kind]
		if !ok {
			panic("a flag of a kind the table has no name for: " + f.Kind)
		}
		if strings.Contains(f.Help, "`") {
			panic("a back quote names the value of -" + f.Names[0] + ", which src/cli/help.rs does not read")
		}
		list := strings.ReplaceAll(quoted(f.Names), " ", ", ")
		fmt.Fprintf(out, "\n/// `-%s`: %s.\nconst %s: Flag = Flag { names: &[%s], kind: Kind::%s, default: %q, help: %q };\n",
			strings.Join(f.Names, "`, `-"), strings.ToLower(kind), names.name(f), list, kind, f.Default, f.Help)
	}
	printFlagLists(out, root, names)
}

// printFlagLists prints the flags of c and of every command under it.
func printFlagLists(out *bufio.Writer, c cmd.CommandInfo, names *flagNames) {
	fmt.Fprintf(out, "\n/// The flags of `%s`.\npub const %s: &[Flag] = &[", c.Path, constant(c.Path))
	for _, f := range c.Flags {
		fmt.Fprintf(out, "%s, ", names.name(f))
	}
	fmt.Fprint(out, "];\n")
	for _, child := range c.Children {
		printFlagLists(out, child, names)
	}
}

func printCommand(out *bufio.Writer, c cmd.CommandInfo) {
	detail, tail := split(c.Detail)
	if len(c.Flags) > 0 && !c.ListsFlags {
		panic("the help of " + c.Path + " leaves out its flags, and src/cli/help.rs lists the flags of every command")
	}
	fmt.Fprintf(out, "Command { name: %q, path: %q, usage: %q, short: %q, detail: %q, tail: %q, flags: flags::%s, children: &[",
		c.Name, c.Path, c.Usage, c.Short, detail, tail, constant(c.Path))
	for i, child := range c.Children {
		if c.Path == "gopls" && i == 0 {
			fmt.Fprint(out, "SERVE,")
			continue
		}
		printCommand(out, child)
		fmt.Fprint(out, ",")
	}
	fmt.Fprint(out, "] }")
}
