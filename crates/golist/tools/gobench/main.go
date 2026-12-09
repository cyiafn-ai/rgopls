// Command gobench times the go command on the case of examples/bench.rs
// and prints the same line, through the Go twin of the stopwatch crate.
//
//	(cd crates/golist/tools/gobench && GOTOOLCHAIN=go1.27.0 go run . <dir> <patterns>)
//
// The case is one run of `go list` as gopls runs it, with -test, in
// the directory. The build cache is the one of the environment, and one
// run before the timing fills it: the go command keeps its index of the
// standard library and the files of the cgo tool there, so the time is
// the one of a second run, the best the go command does. Its work is the
// number of packages. GOWORK is the one of the environment, as in
// examples/bench.rs.
package main

import (
	"bytes"
	"fmt"
	"os"
	"os/exec"

	"rgopls.local/stopwatch"
)

// fields are the fields gopls asks go list for.
const fields = "Name,ImportPath,Error,Dir,GoFiles,IgnoredGoFiles,IgnoredOtherFiles,CFiles,CgoFiles,CXXFiles,MFiles,HFiles,FFiles,SFiles,SwigFiles,SwigCXXFiles,SysoFiles,TestGoFiles,XTestGoFiles,CompiledGoFiles,DepOnly,Imports,ImportMap,TestImports,XTestImports,ForTest,DepsErrors,Module,EmbedFiles"

// list runs go list in dir and counts the packages it prints.
func list(dir string, patterns []string) (int, error) {
	args := append([]string{
		"list", "-e", "-json=" + fields, "-compiled=true", "-test=true",
		"-export=false", "-deps=true", "-find=false", "-pgo=off", "--",
	}, patterns...)
	cmd := exec.Command("go", args...)
	cmd.Dir = dir
	cmd.Env = append(os.Environ(), "GOFLAGS=")
	out, err := cmd.Output()
	if err != nil {
		return 0, err
	}
	// Every package is one object that starts a line.
	return bytes.Count(out, []byte("\n{\n")) + 1, nil
}

func main() {
	if len(os.Args) < 3 {
		fmt.Fprintln(os.Stderr, "usage: gobench <dir> <patterns>")
		os.Exit(2)
	}
	dir, patterns := os.Args[1], os.Args[2:]
	if _, err := list(dir, patterns); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	stopwatch.Report("list/"+dir, func() int {
		count, _ := list(dir, patterns)
		return count
	})
}
