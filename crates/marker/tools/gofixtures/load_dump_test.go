// This file is part of rgopls, not of gopls. It is copied beside gopls's
// marker_test.go (see ../../CLAUDE.md) so that it can call the unexported
// loader of the upstream marker runner and record what it makes of the
// vendored tests and of the small archives in loadCases.

package marker

import (
	"bufio"
	"fmt"
	"maps"
	"os"
	"path/filepath"
	"slices"
	"strconv"
	"strings"
	"testing"
)

// loadFlags are the texts of "flags" files, sound and not.
var loadFlags = []string{
	"", "-cgo", "-cgo=false", "--cgo=T", "-cgo=maybe", "-cgo true", "-min_go go1.22",
	"-min_go=go1.22 -max_go go1.30", "-min_go", "-min_go= -cgo", "-min_go -cgo",
	"-min_go_command=go1.23\n-max_go_command=go1.25", "-min_go=a -min_go=b",
	"-write_sumfile=a,b -write_sumfile=c", "-write_sumfile=", "-write_sumfile=a,,b",
	"-skip_goos=plan9,windows -skip_goarch=386,arm -skip_goarch wasm",
	"-- extra", "--", "-", "---x", "-=x", "--=x", "-unknown", "-h", "-help",
	"-filter_builtins=false -filter_keywords=0", "-filter_builtins=F -filter_builtins=TRUE",
	"-errors_ok -mcp -ignore_extra_diags", "x -cgo", "-cgo -- -mcp", "-cgo --",
	"-errors_ok=1 -mcp=t -cgo=True", "-cgo=tRUE", "-cgo=", "-min_go=go1.22=x",
}

// loadSections are archive sections that are added to a small archive.
var loadSections = []string{
	"-- env --\nA=b C= D=e=f\n", "-- env --\nA\n", "-- env --\n=d A=1 A=2\n", "-- env --\n",
	"-- settings.json --\n{\"a\": 1, \"b\": {\"c\": [true]}}\n", "-- settings.json --\n[1]\n",
	"-- settings.json --\nnull\n", "-- settings.json --\n{\n", "-- settings.json --\n\"x\"\n",
	"-- settings.json --\n", "-- settings.json --\n{} x\n", "-- settings.json --\n{\"a\":1,\"a\":2}\n",
	"-- capabilities.json --\n{\"x\": 1}\n", "-- capabilities.json --\nnot json\n",
	"-- skip --\nfirst line\nsecond line\n\n", "-- skip --\n", "-- skip --\n  \n",
	"-- b.go --\npackage b // @loc(x, \"b\")\n", "-- b.go --\npackage b\n\nvar s = \"// @\"\n",
	"-- b.go --\npackage b //@loc(\n", "-- b.go --\npackage b //@loc(x, \"b\"), diag(\"b\", re\"x\")\n",
	"-- go.mod --\nmodule testdata\n", "-- sub/go.mod --\nmodule testdata/x\n",
	"-- sub/go.mod --\nmodule example.com //@loc(m, \"example\")\n", "-- go.modx --\nmodule testdata\n",
	"-- @new/a.go --\ndata\n", "-- @new --\ndata\n-- @new/ --\nmuch more\n", "-- @ --\ndata\n",
	"-- proxy/example.com@v1.0.0/go.mod --\nmodule example.com\n", "-- proxy --\nx\n",
	"-- a.go --\npackage a\n", "-- flags --\n-cgo\n-- flags --\n-mcp\n", "-- notes.txt --\n//@loc(a, \"b\")\n",
	"-- c.go --\npackage c\n-- oops\n",
}

func loadCases() []string {
	const base = "A comment.\n-- a.go --\npackage a //@loc(a, \"a\")\n"
	cases := []string{"", "only a comment\n", "x\n-- bad\n" + base, "-- bad\n" + base, base}
	for _, flags := range loadFlags {
		cases = append(cases, base+"-- flags --\n"+flags+"\n")
	}
	for _, section := range loadSections {
		cases = append(cases, base+section)
	}
	return cases
}

func size(files map[string][]byte) string {
	total := 0
	for _, data := range files {
		total += len(data)
	}
	return fmt.Sprintf("%d/%d", len(files), total)
}

// summarize writes what the loader made of a test: the sizes of its parts,
// then each setting that is not at its default.
func summarize(t *markerTest) string {
	ids, entries, bytes := 0, 0, 0
	for _, golden := range t.golden {
		ids++
		for _, data := range golden.data {
			entries++
			bytes += len(data)
		}
	}
	parts := []string{fmt.Sprintf("files=%s proxy=%s golden=%d/%d/%d notes=%d",
		size(t.files), size(t.proxyFiles), ids, entries, bytes, len(t.notes))}
	text := func(name, value string) {
		if value != "" {
			parts = append(parts, fmt.Sprintf("%s=%q", name, value))
		}
	}
	flag := func(name string, value, byDefault bool) {
		if value != byDefault {
			parts = append(parts, fmt.Sprintf("%s=%t", name, value))
		}
	}
	text("skip", t.skipReason)
	text("min_go", t.minGoVersion)
	text("max_go", t.maxGoVersion)
	text("min_go_command", t.minGoCommandVersion)
	text("max_go_command", t.maxGoCommandVersion)
	list := func(name string, items []string) {
		if len(items) > 0 {
			parts = append(parts, fmt.Sprintf("%s=%q", name, items))
		}
	}
	list("write_sumfile", t.writeGoSum)
	list("skip_goos", t.skipGOOS)
	list("skip_goarch", t.skipGOARCH)
	flag("cgo", t.cgo, false)
	flag("ignore_extra_diags", t.ignoreExtraDiags, false)
	flag("filter_builtins", t.filterBuiltins, true)
	flag("filter_keywords", t.filterKeywords, true)
	flag("errors_ok", t.errorsOK, false)
	flag("mcp", t.mcp, false)
	var env []string
	for _, key := range slices.Sorted(maps.Keys(t.env)) {
		env = append(env, key+"="+t.env[key])
	}
	text("env", strings.Join(env, ","))
	if t.settings != nil {
		parts = append(parts, fmt.Sprintf("settings=%q", strings.Join(slices.Sorted(maps.Keys(t.settings)), ",")))
	}
	if t.capabilities != nil {
		parts = append(parts, fmt.Sprintf("capabilities=%d", len(t.capabilities)))
	}
	return strings.Join(parts, " ")
}

// TestRgoplsDumpLoad writes vendored.tsv and cases.tsv into the directory
// that RGOPLS_DUMP_DIR names.
func TestRgoplsDumpLoad(t *testing.T) {
	dir := os.Getenv("RGOPLS_DUMP_DIR")
	if dir == "" {
		t.Skip("RGOPLS_DUMP_DIR is not set")
	}
	write := func(name string, lines func(out *bufio.Writer)) {
		file, err := os.Create(filepath.Join(dir, name))
		if err != nil {
			t.Fatal(err)
		}
		out := bufio.NewWriter(file)
		lines(out)
		if err := out.Flush(); err != nil {
			t.Fatal(err)
		}
		if err := file.Close(); err != nil {
			t.Fatal(err)
		}
	}
	tests, err := loadMarkerTests("testdata")
	if err != nil {
		t.Fatal(err)
	}
	write("vendored.tsv", func(out *bufio.Writer) {
		for _, test := range tests {
			fmt.Fprintf(out, "%s\t%s\n", test.name, summarize(test))
		}
	})
	write("cases.tsv", func(out *bufio.Writer) {
		for _, content := range loadCases() {
			answer := "E"
			if test, err := loadMarkerTest("case", []byte(content)); err == nil {
				answer = summarize(test)
			}
			fmt.Fprintf(out, "%s\t%s\n", strconv.Quote(content), answer)
		}
	})
}
