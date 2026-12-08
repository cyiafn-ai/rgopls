package main

import (
	"bufio"
	"encoding/json"
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"regexp"
)

var (
	// dispatched matches one case of gopls's serverDispatch: the method,
	// the type its parameters decode into if it has any, and the
	// function of the server that it calls.
	dispatched = regexp.MustCompile(`(?s)case "([^"]+)":\n(?:\t\tvar params (\w+)\n.*?)?\t\t(?:resp, )?err := server\.(\w+)\(`)
	// missing matches a function of the server that gopls does not have.
	missing = regexp.MustCompile(`return (?:nil, )?notImplemented\("(\w+)"\)`)
)

// printMethods writes src/serve/table/methods.rs from the gopls module
// under src.
func printMethods(out *bufio.Writer, src string) {
	server, err := os.ReadFile(filepath.Join(src, "internal", "protocol", "tsserver.go"))
	if err != nil {
		panic(err)
	}
	stubs, err := os.ReadFile(filepath.Join(src, "internal", "server", "unimplemented.go"))
	if err != nil {
		panic(err)
	}
	absent := map[string]bool{}
	for _, m := range missing.FindAllSubmatch(stubs, -1) {
		absent[string(m[1])] = true
	}
	fmt.Fprint(out, "//! Every method that gopls v0.24.0 dispatches to its server, sorted by\n//! name. `tools/gofixtures/record.sh table` writes this file from\n//! gopls's `tsserver.go` and `unimplemented.go`. Do not edit it.\n\nuse super::Method;\n\n/// The methods, sorted by name.\npub const METHODS: &[Method] = &[\n")
	for _, m := range dispatched.FindAllSubmatch(server, -1) {
		params := string(m[2])
		if params != "" {
			params = "protocol." + params
		}
		fmt.Fprintf(out, "    Method {\n        name: %q,\n        function: %q,\n        params: %q,\n        implemented: %v,\n    },\n", m[1], m[3], params, !absent[string(m[3])])
	}
	fmt.Fprint(out, "];\n")
}

// module is one module of a build, as `gopls version -json` prints it.
type module struct {
	Path, Version, Sum string
}

func (m module) rust() string {
	return fmt.Sprintf("Module {\n    path: %q,\n    version: %q,\n    sum: %q,\n}", m.Path, m.Version, m.Sum)
}

// printModules writes src/serve/table/modules.rs from what the gopls
// binary says about its build.
func printModules(out *bufio.Writer, gopls string) {
	text, err := exec.Command(gopls, "version", "-json").Output()
	if err != nil {
		panic(err)
	}
	var build struct {
		GoVersion string
		Main      module
		Deps      []module
	}
	if err := json.Unmarshal(text, &build); err != nil {
		panic(err)
	}
	fmt.Fprint(out, "//! The build of gopls v0.24.0 that rgopls says it is: the Go release and\n//! the modules of `gopls version -json`. `tools/gofixtures/record.sh table`\n//! writes this file from the gopls binary. Do not edit it.\n\nuse super::Module;\n\n")
	fmt.Fprintf(out, "/// The Go release that built it.\npub const GO_VERSION: &str = %q;\n\n", build.GoVersion)
	fmt.Fprintf(out, "/// The main module.\npub const MAIN: Module = %s;\n\n", build.Main.rust())
	fmt.Fprint(out, "/// The modules it depends on, sorted by path.\npub const DEPS: &[Module] = &[\n")
	for _, dep := range build.Deps {
		fmt.Fprintf(out, "%s,\n", dep.rust())
	}
	fmt.Fprint(out, "];\n")
}
