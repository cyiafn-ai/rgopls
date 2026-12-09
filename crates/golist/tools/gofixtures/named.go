package main

import (
	"fmt"
	"os"
	"path/filepath"
	"strings"
)

// filesStop is why rgopls does not answer where Go files on the command
// line stop the go command.
const filesStop = "Go files on the command line stop the go command"

// What the go command makes of its arguments where they name Go files.
const (
	// namedNone: no argument is a Go file, so they are patterns.
	namedNone = iota
	// namedNotGo: an argument is no Go file. The go command answers
	// with one package that has an error, and reads no go.mod file.
	namedNotGo
	// namedStop: the go command stops before it reads a go.mod file,
	// over a file that is not there or is a directory, or over files
	// of two directories.
	namedStop
	// namedFiles: the files make one package.
	namedFiles
)

// named says what the go command, run in dir, makes of the arguments:
// the start of its PackagesAndErrors and of its GoFilesPackage. The
// recorder holds the go command to it, so a rule that is wrong here
// stops the recording.
func named(dir string, arguments []string) int {
	isFile := func(argument string) bool {
		if !filepath.IsAbs(argument) {
			argument = filepath.Join(dir, argument)
		}
		info, err := os.Stat(argument)
		return err == nil && !info.IsDir()
	}
	kind := namedNone
	for _, argument := range arguments {
		if strings.HasSuffix(argument, ".go") && isFile(argument) {
			kind = namedFiles
		}
	}
	if kind == namedNone {
		return namedNone
	}
	for _, argument := range arguments {
		if !strings.HasSuffix(argument, ".go") {
			return namedNotGo
		}
	}
	for _, argument := range arguments {
		if !isFile(argument) || filepath.Dir(argument) != filepath.Dir(arguments[0]) {
			return namedStop
		}
	}
	return namedFiles
}

// scanStops are the complaints of the go command where the Go files of
// its command line stop it once it has read go.mod: no file is left for
// the build, or one has a NUL byte.
var scanStops = []string{"go: no Go source files", "unexpected NUL in input"}

// stopsOverScan reports whether the go command complained of the Go
// files of its command line after it had read go.mod.
func stopsOverScan(stderr string) bool {
	for _, words := range scanStops {
		if strings.Contains(stderr, words) {
			return true
		}
	}
	return false
}

// checkNamed stops the recording where the go command did not do with
// Go files on its command line what named says: stop over them before
// anything else, or answer.
func checkNamed(kind int, failed bool, stderr string, in input) {
	isStatStop := strings.HasPrefix(stderr, "stat ") || strings.Contains(stderr, " is a directory, should be a Go file") ||
		strings.Contains(stderr, "named files must all be in one directory")
	switch {
	case kind == namedStop && !(failed && isStatStop), kind != namedStop && isStatStop, kind == namedNotGo && failed,
		kind != namedFiles && stopsOverScan(stderr):
		check(fmt.Errorf("the go command does not take its arguments as the recorder does (%d):\n%s\n%s", kind, stderr, in))
	}
}

// placed is the answer for Go files in the directory dir where the go
// command gave answer. In GOROOT or GOPATH the package of the files has
// the import path of its directory while it is loaded, which rgopls
// leaves to the go command. rgopls gives the reason it meets first, so
// an edited input has every reason that holds. A seed has one.
func placed(answer, dir, root, goroot string, isSeed bool) string {
	isInside := false
	for _, source := range sources(root, goroot) {
		isInside = isInside || under(dir, source)
	}
	why := "needs go: " + inGopath
	switch {
	case !isInside || answer == dropped || strings.Contains(answer, why):
		return answer
	case !strings.HasPrefix(answer, "needs go: "):
		return why
	case isSeed:
		check(fmt.Errorf("a seed with Go files in GOROOT or GOPATH and a second reason: %s", answer))
	}
	return why + "\nor\n" + answer
}
