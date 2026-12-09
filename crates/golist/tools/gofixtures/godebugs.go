package main

import (
	"bufio"
	"bytes"
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"regexp"
	"runtime"
	"slices"
	"strconv"
	"strings"
)

// A setting of Go's table internal/godebugs: a row of All or of Removed.
// A row in a comment is no setting.
var settingName = regexp.MustCompile(`(?m)^\t+\{Name: "([^"]+)"`)

// The values each setting is tried with, and the settings beside those
// of Go's table. The line of a setting is `godebug name=value`, so a
// value has no space, and no comma, with which go.mod does not parse.
var (
	settingValues = []string{"0", "1", "2", "x", "go1.27"}
	otherSettings = []string{
		"nosuch=1", "Panicnil=1", "panicnil2=1", "default=go1.27", "default=go1.27.0", "default=go1.21",
		"default=go1.28", "default=go1.27.1", "default=go1.99rc1", "default=1.27", "default=go", "default=gox",
		"default=go1.27-x", "multipartfiles=1",
	}
)

// recordSettings writes what the go command says of each setting of its
// own table and of a few others as a godebug line of go.mod: `ok`, or
// its complaint. The names come from the source of the Go that runs, so
// the test that reads the answers finds a setting that the table of
// rgopls lacks and one that it has too many.
func recordSettings() {
	table, err := os.ReadFile(filepath.Join(runtime.GOROOT(), "src/internal/godebugs/table.go"))
	check(err)
	var names []string
	for _, found := range settingName.FindAllSubmatch(table, -1) {
		names = append(names, string(found[1]))
	}
	slices.Sort(names)
	names = slices.Compact(names)
	if len(names) < 20 {
		check(fmt.Errorf("only %d settings in Go's table", len(names)))
	}
	var settings []string
	for _, name := range names {
		for _, value := range settingValues {
			settings = append(settings, name+"="+value)
		}
	}
	settings = append(settings, otherSettings...)

	dir, err := os.MkdirTemp("", "rgopls-godebugs")
	check(err)
	defer os.RemoveAll(dir)
	out := bufio.NewWriter(os.Stdout)
	defer out.Flush()
	for _, setting := range settings {
		write(filepath.Join(dir, "go.mod"), gomod+"\ngodebug "+setting+"\n")
		command := exec.Command("go", "list", "-m")
		command.Dir = dir
		command.Env = append(os.Environ(), "GOWORK=off", "GOFLAGS=", "GOTOOLCHAIN=local")
		var stderr bytes.Buffer
		command.Stderr = &stderr
		answer := "ok"
		if err := command.Run(); err != nil {
			_, said, found := strings.Cut(stderr.String(), "go: error loading go.mod:\ngo.mod:5: ")
			if !found {
				check(fmt.Errorf("the go command on %q: %s", setting, stderr.String()))
			}
			answer = strings.TrimSuffix(said, "\n")
		}
		fmt.Fprintf(out, "%s\t%s\n", strconv.Quote(setting), strconv.Quote(answer))
	}
}
