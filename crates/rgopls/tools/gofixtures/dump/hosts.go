package main

import (
	"bufio"
	"encoding/json"
	"fmt"
	"go/build"
	"os"
	"os/exec"
	"runtime"
	"slices"
	"strings"

	"golang.org/x/tools/gopls/internal/cache"
)

// A distPort is one line of `go tool dist list -json`.
type distPort struct {
	GOOS, GOARCH string
	CgoSupported bool
}

// toolTags asks the go command for the tool tags of a build for p.
func toolTags(p distPort) []string {
	cmd := exec.Command("go", "list", "-f", "{{join context.ToolTags \" \"}}", "unsafe")
	cmd.Env = append(os.Environ(), "GOOS="+p.GOOS, "GOARCH="+p.GOARCH)
	text, err := cmd.Output()
	if err != nil {
		panic(err)
	}
	return strings.Fields(string(text))
}

// printHosts writes src/views/table.rs: for every system and processor
// that Go runs on, whether cgo works there and the tool tags a program
// built for it has, and the ports gopls makes views for.
func printHosts(out *bufio.Writer) {
	text, err := exec.Command("go", "tool", "dist", "list", "-json").Output()
	if err != nil {
		panic(err)
	}
	var ports []distPort
	if err := json.Unmarshal(text, &ports); err != nil {
		panic(err)
	}
	fmt.Fprint(out, "//! What gopls v0.24.0, built with go1.27.0, judges build constraints\n//! with on each system it runs on, and the ports it makes views for.\n//! `tools/gofixtures/record.sh table` writes this file from the `go`\n//! command and gopls's `preferredPorts`. Do not edit it.\n\nuse super::port::Host;\n\n")
	var sets [][]string
	rows := make([]int, len(ports))
	for i, p := range ports {
		tags := toolTags(p)
		if p.GOOS == runtime.GOOS && p.GOARCH == runtime.GOARCH && (!slices.Equal(tags, build.Default.ToolTags) || p.CgoSupported != build.Default.CgoEnabled) {
			panic(fmt.Sprintf("the go command says %v for this system, the recorder has %v", tags, build.Default.ToolTags))
		}
		rows[i] = slices.IndexFunc(sets, func(set []string) bool { return slices.Equal(set, tags) })
		if rows[i] < 0 {
			rows[i] = len(sets)
			sets = append(sets, tags)
		}
	}
	for i, set := range sets {
		fmt.Fprintf(out, "/// One set of tool tags.\nconst TAGS_%d: &[&str] = &[", i)
		for _, tag := range set {
			fmt.Fprintf(out, "%q, ", tag)
		}
		fmt.Fprint(out, "];\n\n")
	}
	fmt.Fprintf(out, "/// The release of Go that gopls was built with: the 27 of go1.27.\npub const RELEASE: u32 = %d;\n\n", len(build.Default.ReleaseTags))
	fmt.Fprint(out, "/// Every system and processor, sorted by both names.\npub const HOSTS: &[Host] = &[\n")
	for i, p := range ports {
		fmt.Fprintf(out, "Host::new(%q, %q, %v, TAGS_%d),\n", p.GOOS, p.GOARCH, p.CgoSupported, rows[i])
	}
	fmt.Fprint(out, "];\n\n/// The ports gopls makes a view for when a file is not for the port of\n/// its folder, in gopls's order of preference: a system and a processor\n/// each. gopls lists some twice, and only the first of two counts.\npub const PORTS: &[(&str, &str)] = &[\n")
	for _, port := range cache.RgoplsPorts() {
		goos, goarch, _ := strings.Cut(port, "/")
		fmt.Fprintf(out, "(%q, %q),\n", goos, goarch)
	}
	fmt.Fprint(out, "];\n")
}
