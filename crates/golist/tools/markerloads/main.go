// Command markerloads measures which loads of gopls this crate answers.
// It stands in for the go command while gopls runs, hands every call on
// to the real one, and for a load, which is a `go list` with -json and
// patterns after `--`, also asks this crate in the same directory with
// the same settings.
// Afterwards it counts the loads by what this crate did with them.
//
//	cd crates/golist/tools/markerloads
//	GOTOOLCHAIN=go1.27.0 go build -o /tmp/markerloads/bin/go .
//	cargo build --release -p golist --example bench -p marker --example run
//	export MARKERLOADS_LOG=/tmp/markerloads/log MARKERLOADS_GO=$(GOTOOLCHAIN=go1.27.0 go env GOROOT)/bin/go
//	export MARKERLOADS_BENCH=$PWD/../../../../target/release/examples/bench
//	PATH=/tmp/markerloads/bin:$PATH GOTOOLCHAIN=go1.27.0 ../../../../target/release/examples/run \
//	    ../../../../third_party/gopls/marker/testdata <gopls>
//	/tmp/markerloads/bin/go summary
//
// gopls runs its go command with GOTOOLCHAIN=local, so MARKERLOADS_GO
// must be the binary of the toolchain itself.
package main

import (
	"bytes"
	"encoding/json"
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"reflect"
	"sort"
	"strings"
	"time"
)

// call is one call of the go command as the log keeps it.
type call struct {
	Dir  string
	Args []string
	// Env has the settings that decide how the go command loads.
	Env map[string]string
	// Go and Golist are what the two printed for a load, and the exit
	// codes say whether each answered.
	Go, Golist         string
	GolistErr          string
	GoExit, GolistExit int
}

// load returns the patterns of a call that loads packages. gopls also
// lists modules with `go list -m -json`, without `--`, and those calls
// are no loads.
func (c *call) load() ([]string, bool) {
	isList := false
	for i, arg := range c.Args {
		isList = isList || c.Args[0] == "list" && strings.HasPrefix(arg, "-json")
		if arg == "--" {
			return c.Args[i+1:], isList
		}
	}
	return nil, false
}

func check(err error) {
	if err != nil {
		fmt.Fprintln(os.Stderr, "markerloads:", err)
		os.Exit(2)
	}
}

func main() {
	if len(os.Args) == 2 && os.Args[1] == "summary" {
		summary(os.Getenv("MARKERLOADS_LOG"))
		return
	}
	real, log := os.Getenv("MARKERLOADS_GO"), os.Getenv("MARKERLOADS_LOG")
	dir, err := os.Getwd()
	check(err)
	c := call{Dir: dir, Args: os.Args[1:], Env: map[string]string{}}
	for _, name := range []string{"GOFLAGS", "GO111MODULE", "GOWORK", "GOPATH", "GOMODCACHE", "GOPROXY"} {
		c.Env[name] = os.Getenv(name)
	}
	patterns, isLoad := c.load()
	command := exec.Command(real, c.Args...)
	command.Stdin, command.Stderr = os.Stdin, os.Stderr
	var stdout bytes.Buffer
	command.Stdout = &stdout
	c.GoExit = exit(command.Run())
	os.Stdout.Write(stdout.Bytes())
	if isLoad {
		c.Go = stdout.String()
		c.ask(real, patterns)
	}
	text, err := json.Marshal(c)
	check(err)
	check(os.MkdirAll(log, 0o777))
	name := fmt.Sprintf("%d-%d.json", time.Now().UnixNano(), os.Getpid())
	check(os.WriteFile(filepath.Join(log, name), text, 0o666))
	os.Exit(c.GoExit)
}

// exit is the exit code of a command that ran and returned err.
func exit(err error) int {
	if failed, isExit := err.(*exec.ExitError); isExit {
		return failed.ExitCode()
	}
	check(err)
	return 0
}

// ask runs this crate on the patterns of a load, for the build that the
// go command real has here.
func (c *call) ask(real string, patterns []string) {
	format := `{{context.GOOS}} {{context.GOARCH}} {{context.CgoEnabled}} {{join context.ToolTags " "}}`
	out, err := exec.Command(real, "list", "-e", "-f", format, "--", "unsafe").Output()
	check(err)
	build := strings.Fields(string(out))
	goroot := filepath.Dir(filepath.Dir(real))
	bench := exec.Command(os.Getenv("MARKERLOADS_BENCH"), append([]string{"json", goroot, c.Dir}, patterns...)...)
	cache := c.Env["GOMODCACHE"]
	if cache == "" {
		cache = filepath.Join(c.Env["GOPATH"], "pkg", "mod")
	}
	bench.Env = append(os.Environ(), "BENCH_GOOS="+build[0], "BENCH_GOARCH="+build[1], "BENCH_CGO="+build[2],
		"BENCH_TOOL_TAGS="+strings.Join(build[3:], " "), "GOMODCACHE="+cache)
	var stdout, stderr bytes.Buffer
	bench.Stdout, bench.Stderr = &stdout, &stderr
	c.GolistExit = exit(bench.Run())
	c.Golist, c.GolistErr = stdout.String(), strings.TrimSpace(stderr.String())
}

// packages reads a listing. The files that the go command and the cgo
// tool write into the build cache are named as this crate names them,
// and the errors of dependencies are sorted, since Go keeps those with
// one import path in the order of a map.
func packages(listing string) []map[string]any {
	var all []map[string]any
	decoder := json.NewDecoder(strings.NewReader(listing))
	for decoder.More() {
		var p map[string]any
		check(decoder.Decode(&p))
		rename := func(field, name string) {
			files, _ := p[field].([]any)
			for i, file := range files {
				if path, _ := file.(string); filepath.IsAbs(path) && strings.HasSuffix(path, "-d") {
					files[i] = name
				}
			}
		}
		rename("GoFiles", "<testmain>")
		rename("CompiledGoFiles", "<cgo>")
		if errors, isList := p["DepsErrors"].([]any); isList {
			sort.Slice(errors, func(i, j int) bool {
				return fmt.Sprint(errors[i]) < fmt.Sprint(errors[j])
			})
		}
		all = append(all, p)
	}
	return all
}

// kind names the patterns of a load by what they are.
func kind(patterns []string) string {
	kinds := map[string]bool{}
	for _, p := range patterns {
		isDir := strings.HasPrefix(p, "/") || strings.HasPrefix(p, ".")
		switch {
		case strings.HasSuffix(p, ".go"):
			kinds["file"] = true
		case p == "builtin":
			kinds[p] = true
		case strings.HasSuffix(p, "/...") && isDir:
			kinds["dir/..."] = true
		case isDir:
			kinds["dir"] = true
		default:
			kinds["path"] = true
		}
	}
	names := make([]string, 0, len(kinds))
	for name := range kinds {
		names = append(names, name)
	}
	sort.Strings(names)
	return strings.Join(names, " ")
}

// summary counts the calls in the log and the loads by their outcome.
func summary(log string) {
	names, err := filepath.Glob(filepath.Join(log, "*.json"))
	check(err)
	verbs, outcomes, kinds := map[string]int{}, map[string]int{}, map[string]int{}
	different := []string{}
	for _, name := range names {
		text, err := os.ReadFile(name)
		check(err)
		var c call
		check(json.Unmarshal(text, &c))
		if len(c.Args) > 0 {
			verbs[c.Args[0]]++
		}
		patterns, isLoad := c.load()
		if !isLoad {
			continue
		}
		kinds[kind(patterns)+", GO111MODULE="+c.Env["GO111MODULE"]]++
		outcome := "different"
		switch {
		case c.GolistExit != 0:
			// The reason names a directory of one test.
			reason, _, _ := strings.Cut(c.GolistErr, "/")
			outcome = "left to the go command: " + reason
		case c.GoExit == 0 && reflect.DeepEqual(packages(c.Go), packages(c.Golist)):
			outcome = "equal"
		default:
			different = append(different, name)
		}
		outcomes[outcome]++
	}
	for _, counts := range []map[string]int{verbs, kinds, outcomes} {
		lines := make([]string, 0, len(counts))
		for name, count := range counts {
			lines = append(lines, fmt.Sprintf("%6d %s", count, name))
		}
		sort.Sort(sort.Reverse(sort.StringSlice(lines)))
		fmt.Println(strings.Join(lines, "\n") + "\n")
	}
	fmt.Println(strings.Join(different, "\n"))
}
