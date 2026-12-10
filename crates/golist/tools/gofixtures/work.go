package main

import (
	"fmt"
	"go/version"
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"strings"
)

// workStops is why rgopls does not answer where the go command stops
// over go.work or over the go.mod file of a module that go.work names.
const workStops = "go.work or a go.mod file it names stops the go command"

// noSum is why rgopls does not answer for a workspace where a file
// that the go command reads from the module cache has no hash in
// go.work.sum or in the go.sum file of a module: the go command then
// asks the checksum database, or takes the file as it is where there
// is none, and writes go.work.sum.
const noSum = "a module that go.sum has no line for"

// workModuleStops has the words of the go command where it stops over
// what a module of a workspace requires.
var workModuleStops = []string{"checksum mismatch", "malformed go.sum", "verifying "}

// newerDependency finds the words of the go command for a required
// module that is written for a newer Go. Its words for a module of the
// workspace or for go.work name no version of a module. A module
// that a directory stands in the place of is named by the directory.
var newerDependency = regexp.MustCompile(`(@\S+|module \S+) requires go >= `)

// lacksSum says whether a module of the module cache has a file, its
// go.mod file or the list of all its files, whose hash is in no file
// with hashes of the input. Where the go command reads such a file in
// a workspace it goes on without a word, as the recorder runs it, and
// may stop over what comes next. rgopls leaves the input to it at the
// missing hash.
func lacksSum(files []file) bool {
	sums := ""
	for _, f := range files {
		if base := filepath.Base(f.path); (base == "go.sum" || base == "go.work.sum") && !strings.HasPrefix(f.path, "mc/") {
			sums += "\n" + f.content
		}
	}
	for _, c := range cachedModules(files) {
		keys, _ := c.sums()
		for _, key := range keys {
			if !strings.Contains(sums, "\n"+key+" h1:") {
				return true
			}
		}
	}
	return false
}

// A seen is what the recorder saw of a go command that ran in a
// workspace, beside its answer.
type seen struct {
	// wentOut says that it asked the proxy.
	wentOut bool
	// wroteSums says that it wrote go.work.sum or changed it.
	wroteSums bool
	// lacksSum says that a file of the module cache has no hash.
	lacksSum bool
}

// workSum is the content of the go.work.sum file beside the go.work
// file work, with a mark in front where there is such a file.
func workSum(work string) string {
	data, err := os.ReadFile(work + ".sum")
	if err != nil {
		return ""
	}
	return "+" + string(data)
}

// workFatal has the words of the go command where it stops over a
// workspace.
var workFatal = []string{
	"error loading go.work", "errors parsing go.work", "reading go.work", "listed in go.work file",
	"appears multiple times in workspace", " requires go >= ", "malformed module path",
	"conflicting replacements", "used for two different module paths", "malformed tool path",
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
// go.work that is not done, a vendor directory for a workspace beside
// it and no module.
func workDeclines(work string) []string {
	data, err := os.ReadFile(work)
	if err != nil {
		return nil
	}
	text := string(data)
	var reasons []string
	if len(arguments(text, "replace")) > 0 {
		reasons = append(reasons, "the directive replace in go.work")
	}
	dir := filepath.Dir(work)
	line := goLine.FindStringSubmatch(text)
	// The go command builds from the directory only where go.work names
	// a Go version, and one from 1.14 on, and modules.txt says it is
	// made for a workspace.
	isOld := line == nil || version.Compare("go"+line[1], "go1.14") < 0
	info, err := os.Stat(filepath.Join(dir, "vendor"))
	if err == nil && info.IsDir() && !isOld && vendorIsForWorkspace(dir) {
		reasons = append(reasons, vendors)
	}
	uses := arguments(text, "use")
	if len(uses) == 0 {
		reasons = append(reasons, "a go.work file that names no module")
	}
	var roots []string
	for _, use := range uses {
		use = strings.Trim(use, "\"`")
		if filepath.IsAbs(use) && filepath.Clean(use) != use {
			// The go command keeps such a path as it is written, and
			// so has two names for one directory.
			reasons = append(reasons, "the directive use in go.work")
		}
		if !filepath.IsAbs(use) {
			use = filepath.Join(dir, use)
		}
		roots = append(roots, filepath.Clean(use))
	}
	hasGraph := requiresModules(roots)
	for _, root := range roots {
		for _, why := range replaceDeclines(root, hasGraph) {
			if !slices.Contains(reasons, why) {
				reasons = append(reasons, why)
			}
		}
	}
	if replaceClash(roots) || replaceShares(roots) {
		reasons = append(reasons, workStops)
	}
	return append(reasons, unplaced(roots)...)
}

// workAnswer is the answer for an input with a go.work file, for which
// the go command gave answer or, with failed, stopped with the complaint
// stderr, and of which the recorder saw what saw says. rgopls gives the
// reason it meets first, so an edited input has every reason that
// holds. A seed has one.
func workAnswer(work, answer, stderr string, failed bool, saw seen, isSeed bool) string {
	reasons := workDeclines(work)
	if failed {
		stop := "? " + stderr
		for _, words := range workModuleStops {
			if strings.Contains(stderr, words) {
				stop = stops
			}
		}
		for _, words := range workFatal {
			if strings.Contains(stderr, words) {
				stop = workStops
			}
		}
		if newerDependency.MatchString(stderr) {
			stop = stops
		}
		if stopsOverScan(stderr) {
			stop = filesStop
		}
		// rgopls leaves the input to the go command at a missing hash,
		// which the go command of the recorder passes over before it
		// stops.
		saw.wroteSums = saw.wroteSums || stop == stops && saw.lacksSum
		if !slices.Contains(reasons, stop) {
			reasons = append([]string{stop}, reasons...)
		}
		if saw.wentOut {
			reasons = append(reasons, strings.TrimPrefix(downloads, "needs go: "))
		}
	}
	if saw.wroteSums {
		reasons = append(reasons, noSum)
	}
	if why, isReason := strings.CutPrefix(answer, "needs go: "); isReason && !slices.Contains(reasons, why) {
		reasons = append(reasons, why)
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

// lacked reports whether the go command, with no server to ask, said in
// output that it could not get a file of a module: rgopls leaves a
// listing with such an error to it. With GOPROXY off the go command
// says so. With the directory proxy for a proxy its words depend on
// what is in the way: a file that is not there, a directory in the
// place of the file, which JSON quotes in the error of a package, or
// a file in the place of a directory above it. A path below proxy
// alone says nothing: the go command may run there.
func lacked(output, proxy string) bool {
	for _, said := range []string{
		"module lookup disabled by GOPROXY=off", "reading file://", `read \"file://`,
	} {
		if strings.Contains(output, said) {
			return true
		}
	}
	blocked := regexp.MustCompile(`@v[^\s:"]*: open ` + regexp.QuoteMeta(proxy+"/"))
	return blocked.MatchString(output)
}

// offers says whether the proxy directory of an input has the go.mod
// file of a module that the module cache lacks. The go command may
// have taken it and stopped over what it found, which leaves no trace:
// it keeps no file whose hash is wrong. rgopls leaves the input to the
// go command where it would take such a file, so where the go command
// stops, a download is among the reasons.
func offers(files []file) bool {
	cached := map[string]bool{}
	for _, f := range files {
		cached[f.path] = true
	}
	for _, f := range files {
		rest, isOffer := strings.CutPrefix(f.path, "proxy/")
		if isOffer && strings.HasSuffix(rest, ".mod") && !cached["mc/cache/download/"+rest] {
			return true
		}
	}
	return false
}

// cachedFiles names the files of the module cache below root, for a
// run with a directory as its proxy: the go command took a file from
// the directory when the names change. Its lock files do not count,
// nor do the directories it makes before it asks.
func cachedFiles(root string, isLocal bool) string {
	if !isLocal {
		return ""
	}
	var names []string
	_ = filepath.WalkDir(filepath.Join(root, "mc"), func(name string, entry os.DirEntry, err error) error {
		if err == nil && !entry.IsDir() && !strings.HasSuffix(name, ".lock") {
			names = append(names, name)
		}
		return nil
	})
	return strings.Join(names, "\n")
}
