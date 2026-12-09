package main

import (
	"fmt"
	"go/version"
	"os"
	"path/filepath"
	"regexp"
	"strings"
)

// workStops is why rgopls does not answer where the go command stops
// over go.work or over the go.mod file of a module that go.work names.
const workStops = "go.work or a go.mod file it names stops the go command"

// workRequires is why rgopls does not answer for a workspace with a
// module that requires another: the go command then reads the go.mod
// file of every required module, from the module cache or a proxy,
// whether a package is imported from it or not.
const workRequires = "requirements in a module of a go.work file"

// workFatal has the words of the go command where it stops over a
// workspace.
var workFatal = []string{
	"error loading go.work", "errors parsing go.work", "reading go.work", "listed in go.work file",
	"appears multiple times in workspace", " requires go >= ", "malformed module path",
}

// workFileOf returns the go.work file of the go command that runs in dir
// with GOWORK set to gowork, or nothing where it works without one:
// Go's FindGoWork.
func workFileOf(gowork, dir, goroot string) string {
	if gowork == "off" {
		return ""
	}
	if gowork != "" {
		return gowork
	}
	for {
		name := filepath.Join(dir, "go.work")
		if info, err := os.Stat(name); err == nil && !info.IsDir() {
			return name
		}
		up := filepath.Dir(dir)
		if up == dir || up == goroot {
			return ""
		}
		dir = up
	}
}

// A verb of go.work or go.mod at the start of a line, with what the
// line goes on with.
var directiveLine = regexp.MustCompile(`(?m)^[ \t]*(use|replace|godebug|toolchain|require)\b[ \t]*(.*)$`)

// arguments returns what the directives with verb in text are given: the
// rest of a line, or each line of a block. It reads a file that the go
// command took, so it need not know what is wrong with one.
func arguments(text, verb string) []string {
	var found []string
	for _, at := range directiveLine.FindAllStringSubmatchIndex(text, -1) {
		if text[at[2]:at[3]] != verb {
			continue
		}
		rest := strings.TrimSpace(text[at[4]:at[5]])
		if !strings.HasPrefix(rest, "(") {
			found = append(found, rest)
			continue
		}
		block, _, _ := strings.Cut(text[at[5]:], "\n)")
		for _, line := range strings.Split(block, "\n") {
			line, _, _ = strings.Cut(line, "//")
			if line = strings.TrimSpace(line); line != "" {
				found = append(found, line)
			}
		}
	}
	return found
}

// workDeclines returns why rgopls leaves the workspace of the file work
// to the go command although the command may answer: a directive of
// go.work that is not done, a vendor directory beside it, no module,
// and a module that requires another.
func workDeclines(work string) []string {
	data, err := os.ReadFile(work)
	if err != nil {
		return nil
	}
	text := string(data)
	var reasons []string
	for _, verb := range []string{"replace", "godebug", "toolchain"} {
		if len(arguments(text, verb)) > 0 {
			reasons = append(reasons, "the directive "+verb+" in go.work")
		}
	}
	dir := filepath.Dir(work)
	line := goLine.FindStringSubmatch(text)
	// The go command builds from the directory only where go.work names
	// a Go version, and one from 1.14 on.
	isOld := line == nil || version.Compare("go"+line[1], "go1.14") < 0
	if info, err := os.Stat(filepath.Join(dir, "vendor")); err == nil && info.IsDir() && !isOld {
		reasons = append(reasons, vendors)
	}
	uses := arguments(text, "use")
	if len(uses) == 0 {
		reasons = append(reasons, "a go.work file that names no module")
	}
	for _, use := range uses {
		use = strings.Trim(use, "\"`")
		if !filepath.IsAbs(use) {
			use = filepath.Join(dir, use)
		} else if filepath.Clean(use) != use {
			// The go command keeps such a path as it is written, and
			// so has two names for one directory.
			reasons = append(reasons, "the directive use in go.work")
		}
		mod, err := os.ReadFile(filepath.Join(use, "go.mod"))
		if err == nil && len(arguments(string(mod), "require")) > 0 {
			reasons = append(reasons, workRequires)
			break
		}
	}
	return reasons
}

// workAnswer is the answer for an input with a go.work file, for which
// the go command gave answer or, with failed, stopped with the complaint
// stderr. rgopls gives the reason it meets first, so an edited input
// has every reason that holds. A seed has one.
func workAnswer(work, answer, stderr string, failed, isSeed bool) string {
	reasons := workDeclines(work)
	if failed {
		stop := "? " + stderr
		for _, words := range workFatal {
			if strings.Contains(stderr, words) {
				stop = workStops
			}
		}
		if stopsOverScan(stderr) {
			stop = filesStop
		}
		reasons = append([]string{stop}, reasons...)
	}
	if len(reasons) == 0 {
		return answer
	}
	if len(reasons) > 1 && isSeed {
		check(fmt.Errorf("a seed with a go.work file and two reasons: %s", strings.Join(reasons, ", ")))
	}
	for i, why := range reasons {
		reasons[i] = "needs go: " + why
	}
	return strings.Join(reasons, "\nor\n")
}
