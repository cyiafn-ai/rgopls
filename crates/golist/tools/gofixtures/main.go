// Command gofixtures records what `go list` answers for many small
// modules, one record per line, for the tests in src/tests to compare
// with. A record is an input, a tab and Go's answer, each quoted by
// strconv.Quote.
//
//	cd crates/golist/tools/gofixtures
//	GOTOOLCHAIN=go1.27.0 go run . > /tmp/golist.tsv
//
// The go command that answers is the one that runs this program, with
// the made-up GOROOT of ../../src/tests/testdata/goroot.txtar in place
// of its own, so an answer does not depend on the Go that is installed
// and the test can hold the whole standard library in memory.
//
// With -seeds and the name of a file of seeds, which is seeds, outside,
// work, files, godebug or replace, it records the seeds of that file
// alone, which is what the gate compares on: see ../../CLAUDE.md.
// Otherwise it also edits the seeds of all six at random until it has
// -n inputs, or with -base the seeds of one.
//
// With -godebugs it records instead what the go command says of each
// GODEBUG setting of its table: see godebugs.go.
package main

import (
	"bufio"
	"bytes"
	"encoding/json"
	"flag"
	"fmt"
	"go/version"
	"math/rand"
	"net"
	"net/http"
	"os"
	"os/exec"
	"path/filepath"
	"regexp"
	"runtime"
	"slices"
	"sort"
	"strconv"
	"strings"
	"sync"
	"time"
)

var (
	seedsOnly  = flag.String("seeds", "", "record the seeds of this file alone: seeds, outside, work, files, godebug, replace, unpruned, lines, exclude, depmod or vendor")
	count      = flag.Int("n", 20000, "how many inputs to record")
	baseOnly   = flag.String("base", "", "edit the seeds of this file alone: seeds, outside, work, files, godebug, replace, unpruned, lines, exclude, depmod or vendor")
	seed       = flag.Int64("seed", 1, "the seed of the random edits")
	workers    = flag.Int("j", runtime.NumCPU(), "how many go commands run at once")
	gorootFile = flag.String("goroot", "../../src/tests/testdata/goroot.txtar", "the made-up GOROOT")
	work       = flag.String("work", "/tmp/rgopls-golist", "the directory to work in; the answers name it")
	godebugs   = flag.Bool("godebugs", false, "record what the go command says of each GODEBUG setting instead")
)

// fields is the list go/packages asks for on behalf of gopls.
const fields = "Name,ImportPath,Error,Dir,GoFiles,IgnoredGoFiles,IgnoredOtherFiles,CFiles," +
	"CgoFiles,CXXFiles,MFiles,HFiles,FFiles,SFiles,SwigFiles,SwigCXXFiles,SysoFiles," +
	"TestGoFiles,XTestGoFiles,CompiledGoFiles,DepOnly,Imports,ImportMap,TestImports," +
	"XTestImports,ForTest,DepsErrors,Module,EmbedFiles"

// A file is one file of an input: its path under the work root and what
// it holds. A path that ends in a slash is a directory.
type file struct {
	path, content string
}

// An input is what one record asks: a build, where the go command runs,
// its patterns, and the files that are there.
type input struct {
	goos, goarch string
	cgo          bool
	tags         string
	// old says that the files were written long ago, which lets the go
	// command read their directories through its index.
	old   bool
	tests bool
	// mode is GO111MODULE: on, which is how the go command takes a
	// variable that is not set, auto or off.
	mode string
	// gowork is GOWORK where it is set: off, or the path of a go.work
	// file.
	gowork string
	// goproxy is GOPROXY where the go command has no server to ask:
	// off, or dir for the directory proxy beside the files. It counts
	// for a workspace alone, as it does for rgopls.
	goproxy  string
	cwd      string
	patterns []string
	files    []file
	// declined is why rgopls leaves the input to the go command. The go
	// command is then not asked.
	declined string
}

// String is the input as the test reads it: a line of fields with tabs
// between them, then the files as a txtar archive.
func (in input) String() string {
	var text strings.Builder
	flag := func(on bool, yes, no string) string {
		if on {
			return yes
		}
		return no
	}
	head := []string{
		in.goos, in.goarch, flag(in.cgo, "cgo", "nocgo"), flag(in.tags == "", "-", in.tags),
		toolTags(in.goos, in.goarch), flag(in.old, "old", "new"), flag(in.tests, "test", "notest"),
		in.mode + flag(in.gowork == "", "", ",work="+in.gowork) + flag(in.goproxy == "", "", ",proxy="+in.goproxy), in.cwd,
	}
	text.WriteString(strings.Join(append(head, in.patterns...), "\t"))
	text.WriteString("\n")
	for _, f := range in.files {
		fmt.Fprintf(&text, "-- %s --\n%s", f.path, f.content)
	}
	return text.String()
}

var (
	toolTagsOf   = map[string]string{}
	toolTagsLock sync.Mutex
)

// toolTags asks the go command which tags it sets by itself for a
// system: the experiments and the level of the architecture.
func toolTags(goos, goarch string) string {
	toolTagsLock.Lock()
	defer toolTagsLock.Unlock()
	key := goos + "/" + goarch
	if tags, ok := toolTagsOf[key]; ok {
		return tags
	}
	command := exec.Command(filepath.Join(runtime.GOROOT(), "bin", "go"), "list", "-f", `{{join context.ToolTags ","}}`, "unsafe")
	command.Env = append(os.Environ(), "GOOS="+goos, "GOARCH="+goarch, "GOFLAGS=", "GOTOOLCHAIN=local")
	command.Dir = os.TempDir()
	out, err := command.Output()
	check(err)
	toolTagsOf[key] = strings.TrimSpace(string(out))
	return toolTagsOf[key]
}

// A proxy is the module proxy of the go command of every worker. It has
// no module. What it counts is that it was asked: there the go command
// would have downloaded a module, and rgopls leaves such an input to it
// whatever the listing says.
type proxy struct {
	url   string
	lock  sync.Mutex
	asked map[string]int
}

// newProxy starts the proxy on a port of this machine.
func newProxy() *proxy {
	listener, err := net.Listen("tcp", "127.0.0.1:0")
	check(err)
	p := &proxy{url: "http://" + listener.Addr().String() + "/", asked: map[string]int{}}
	go func() {
		check(http.Serve(listener, http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
			worker, _, _ := strings.Cut(strings.TrimPrefix(r.URL.Path, "/"), "/")
			p.lock.Lock()
			p.asked[worker]++
			p.lock.Unlock()
			http.NotFound(w, r)
		})))
	}()
	return p
}

// count is how often the go command of a worker has asked.
func (p *proxy) count(worker string) int {
	p.lock.Lock()
	defer p.lock.Unlock()
	return p.asked[worker]
}

func main() {
	flag.Parse()
	if *godebugs {
		recordSettings()
		return
	}
	check(os.RemoveAll(*work))
	modules := newProxy()
	goroot := filepath.Join(*work, "goroot")
	writeGoroot(goroot)

	random := rand.New(rand.NewSource(*seed))
	inputs := seeds(*seedsOnly)
	if *seedsOnly == "" {
		var base []input
		for _, in := range seeds(*baseOnly) {
			if in.declined == "" {
				base = append(base, in)
			}
		}
		for len(inputs) < *count {
			inputs = append(inputs, mutate(random, base[random.Intn(len(base))]))
		}
	}

	answers := make([]string, len(inputs))
	var wait sync.WaitGroup
	next := make(chan int)
	for worker := range *workers {
		wait.Add(1)
		go func() {
			defer wait.Done()
			root := filepath.Join(*work, "k"+strconv.Itoa(worker))
			for i := range next {
				if inputs[i].declined != "" {
					answers[i] = "needs go: " + inputs[i].declined
					continue
				}
				answer := run(modules, goroot, root, i, inputs[i])
				answers[i] = strings.ReplaceAll(answer, root, filepath.Join(*work, "k0"))
			}
		}()
	}
	for i := range inputs {
		next <- i
	}
	close(next)
	wait.Wait()

	out := bufio.NewWriter(os.Stdout)
	defer out.Flush()
	for i, in := range inputs {
		if answers[i] == dropped {
			if *seedsOnly != "" {
				check(fmt.Errorf("the cgo tool refuses a seed:\n%s", in))
			}
			continue
		}
		fmt.Fprintf(out, "%s\t%s\n", strconv.Quote(in.String()), strconv.Quote(answers[i]))
	}
}

func check(err error) {
	if err != nil {
		fmt.Fprintln(os.Stderr, "gofixtures:", err)
		os.Exit(1)
	}
}

// writeGoroot writes the made-up GOROOT. The go command wants the
// compiler to be there before it lists anything, so the tools are those
// of the Go that runs this program.
func writeGoroot(goroot string) {
	archive, err := os.ReadFile(*gorootFile)
	check(err)
	for _, f := range parse(string(archive)) {
		write(filepath.Join(goroot, f.path), f.content)
	}
	write(filepath.Join(goroot, "VERSION"), runtime.Version()+"\n")
	tools := filepath.Join("pkg", "tool", runtime.GOOS+"_"+runtime.GOARCH)
	check(os.MkdirAll(filepath.Join(goroot, "pkg", "tool"), 0o777))
	check(os.Symlink(filepath.Join(runtime.GOROOT(), tools), filepath.Join(goroot, tools)))
	// The go command reads a directory whose files changed in the last
	// two seconds another way, so these did long ago.
	setTimes(filepath.Join(goroot, "src"), time.Date(2019, 1, 1, 0, 0, 0, 0, time.UTC))
}

// setTimes says that everything under root changed at the time then.
func setTimes(root string, then time.Time) {
	check(filepath.Walk(root, func(path string, _ os.FileInfo, err error) error {
		if err != nil {
			return err
		}
		return os.Chtimes(path, then, then)
	}))
}

// parse reads a txtar archive whose files all end in a newline.
func parse(archive string) []file {
	var files []file
	for _, line := range strings.SplitAfter(archive, "\n") {
		name, isMarker := strings.CutPrefix(line, "-- ")
		name, isWhole := strings.CutSuffix(name, " --\n")
		switch {
		case isMarker && isWhole:
			files = append(files, file{path: name})
		case len(files) > 0:
			files[len(files)-1].content += line
		}
	}
	return files
}

func write(path, content string) {
	check(os.MkdirAll(filepath.Dir(path), 0o777))
	check(os.WriteFile(path, []byte(content), 0o666))
}

// run asks the go command and returns its answer: its exit code, what it
// printed and what it complained of. Where the go command gives up, the
// answer is why rgopls leaves such an input to it.
func run(modules *proxy, goroot, root string, index int, in input) string {
	check(os.RemoveAll(root))
	check(os.MkdirAll(filepath.Join(root, in.cwd), 0o777))
	for _, f := range in.files {
		if strings.HasSuffix(f.path, "/") {
			check(os.MkdirAll(filepath.Join(root, f.path), 0o777))
			continue
		}
		content := f.content
		if base := filepath.Base(f.path); base == "go.work" || base == "go.mod" {
			// A go.work file may name a module by its whole path, and
			// a go.mod file a directory that replaces a module.
			content = strings.ReplaceAll(content, filepath.Join(*work, "k0"), root)
		}
		write(filepath.Join(root, f.path), content)
	}
	if in.old {
		// The index is kept under the times of the files, so each
		// record has a time of its own.
		setTimes(root, time.Date(2020, 1, 1, 0, 0, 0, 0, time.UTC).Add(time.Duration(index)*time.Minute))
	} else {
		// A time to come counts as fresh however slow this machine is.
		setTimes(root, time.Now().Add(time.Hour))
	}
	args := []string{
		"list", "-e", "-json=" + fields, "-compiled=true", "-test=" + strconv.FormatBool(in.tests),
		"-export=false", "-deps=true", "-find=false", "-pgo=off",
	}
	if in.tags != "" {
		args = append(args, "-tags="+in.tags)
	}
	args = append(args, "--")
	var arguments []string
	for _, pattern := range in.patterns {
		arguments = append(arguments, strings.ReplaceAll(pattern, filepath.Join(*work, "k0"), root))
	}
	command := exec.Command(filepath.Join(runtime.GOROOT(), "bin", "go"), append(args, arguments...)...)
	command.Dir = filepath.Join(root, in.cwd)
	// Go files on the command line are no patterns. The go command
	// looks at them before it looks for a module.
	kind := named(command.Dir, arguments)
	readsModule := kind == namedNone || kind == namedFiles
	gowork := strings.ReplaceAll(in.gowork, filepath.Join(*work, "k0"), root)
	workFile := workFileOf(gowork, command.Dir, goroot)
	if in.mode == "off" {
		// Without modules the go command does not look at go.work.
		workFile = ""
	}
	isOutside := workFile == "" && withoutModules(in.mode, command.Dir)
	if readsModule && workFile == "" && in.mode == "on" && !hasModule(command.Dir) {
		// The go command has an answer for some patterns even so.
		return "needs go: no go.mod file"
	}
	cgo := "0"
	if in.cgo {
		cgo = "1"
	}
	// The go command lists the compiled files of a package with an
	// error when it has built the same files before and remembers. An
	// answer must not depend on what was asked before, so the go command
	// starts with nothing remembered.
	cache := root + "-cache"
	check(os.RemoveAll(cache))
	// Without a workspace rgopls does not look at GOPROXY, so the go
	// command keeps the proxy that counts what it is asked.
	goproxy, isLocal := modules.url+filepath.Base(root), in.goproxy != "" && workFile != ""
	if isLocal {
		goproxy = "off"
		if in.goproxy == "dir" {
			goproxy = "file://" + filepath.Join(root, "proxy")
		}
	}
	command.Env = []string{
		"GOROOT=" + goroot, "GOTOOLCHAIN=local", "GOFLAGS=", "GOENV=off",
		"GOPROXY=" + goproxy,
		"GOSUMDB=off", "GOOS=" + in.goos, "GOARCH=" + in.goarch, "CGO_ENABLED=" + cgo,
		"GOPATH=" + strings.Join(gopaths(root), string(filepath.ListSeparator)), "GOCACHE=" + cache,
		"GOMODCACHE=" + filepath.Join(root, "mc"),
		"HOME=" + filepath.Join(*work, "home"), "PATH=" + os.Getenv("PATH"),
		"PWD=" + command.Dir,
	}
	if in.mode != "on" {
		command.Env = append(command.Env, "GO111MODULE="+in.mode)
	}
	if gowork != "" {
		command.Env = append(command.Env, "GOWORK="+gowork)
	}
	var stdout, stderr bytes.Buffer
	command.Stdout, command.Stderr = &stdout, &stderr
	asked := modules.count(filepath.Base(root))
	sumsBefore := workSum(workFile)
	sums := usedSums(workFile)
	cachedBefore := cachedFiles(root, isLocal)
	err := command.Run()
	wentOut := modules.count(filepath.Base(root)) > asked
	if isLocal {
		wentOut = lacked(stdout.String()+stderr.String(), filepath.Join(root, "proxy")) || cachedFiles(root, isLocal) != cachedBefore ||
			err != nil && in.goproxy == "dir" && offers(in.files)
	}
	saw := seen{
		wentOut:   wentOut,
		wroteSums: workFile != "" && workSum(workFile) != sumsBefore,
		lacksSum:  lacksSum(in.files, sums),
		unhashed:  unhashed(workFile, sums),
		declares:  cachedDeclaresOther(in.files),
	}
	checkNamed(kind, err != nil, stderr.String(), in)
	if err != nil {
		if _, isExit := err.(*exec.ExitError); !isExit {
			check(err)
		}
		if kind == namedStop {
			return "needs go: " + filesStop
		}
		if isOutside && strings.Contains(stderr.String(), "fatal error: stack overflow") {
			return endless(*seedsOnly != "")
		}
		if isOutside && strings.Contains(stderr.String(), layoutStop) {
			return stopsOverLayout(*seedsOnly != "")
		}
		if workFile != "" {
			return workAnswer(workFile, "", stderr.String(), true, saw, *seedsOnly != "")
		}
		why := reason(stderr.String())
		if (why == filesStop || why == stops) && usesVendor(command.Dir) {
			// rgopls looks at the module before it reads the files, and
			// leaves an old module with a vendor directory to the go
			// command.
			why = vendors
		}
		if isOutside {
			return "needs go: " + why
		}
		return replaced("needs go: "+why, command.Dir, *seedsOnly != "")
	}
	if kind == namedNotGo {
		return canonical(wentOut, stderr.String(), stdout.Bytes(), cache)
	}
	listing := canonical(wentOut, stderr.String(), stdout.Bytes(), cache)
	answer := settled(in, root, goroot, command.Dir, workFile, isOutside, stdout.Bytes(), listing, saw)
	if kind == namedFiles {
		dir := filepath.Dir(arguments[0])
		if !filepath.IsAbs(dir) {
			dir = filepath.Join(command.Dir, dir)
		}
		answer = placed(answer, dir, root, goroot, *seedsOnly != "")
	}
	if isOutside || workFile != "" {
		return answer
	}
	return replaced(answer, command.Dir, *seedsOnly != "")
}

// settled is the answer for an input that the go command listed as
// listing says: the listing, or why rgopls leaves the input to the go
// command even so. The go command ran in dir, with the go.work file
// workFile or with none, and isOutside says that it ran without
// modules.
func settled(in input, root, goroot, dir, workFile string, isOutside bool, stdout []byte, listing string, saw seen) string {
	// Without modules the go command does not read the go.mod file, and
	// with a go.work file it has other rules for one.
	hasMain := !isOutside && workFile == ""
	if hasMain && usesVendor(dir) {
		return "needs go: " + vendors
	}
	if why := declaresOther(string(stdout)); why != "" {
		answer := "needs go: " + why
		if workFile != "" {
			// rgopls may meet a reason of the workspace first.
			answer = workAnswer(workFile, answer, "", false, saw, *seedsOnly != "")
		}
		// It may also meet first what the go command downloaded.
		if strings.HasPrefix(listing, "needs go: ") && !strings.Contains(answer, listing) {
			answer += "\nor\n" + listing
		}
		return answer
	}
	if !isOutside && strings.Count(listing, "go: ignoring package ") > 1 {
		// The go command looks for packages in parallel, so the order of
		// its warnings is a race.
		return "needs go: " + unlistedTwice
	}
	answer := listing
	if workFile != "" && answer != dropped {
		answer = workAnswer(workFile, answer, "", false, saw, *seedsOnly != "")
		if strings.HasPrefix(answer, "needs go: ") {
			return answer
		}
	}
	if isOutside && answer != dropped {
		// rgopls gives the reason that it meets first.
		var reasons []string
		if listsGopath(stdout, root, goroot) {
			reasons = append(reasons, "needs go: "+inGopath)
		}
		if splitsComment(in, stdout, root) {
			reasons = append(reasons, "needs go: "+splitComment)
		}
		if losesImport(in, stdout, root, goroot) {
			reasons = append(reasons, "needs go: "+lost)
		}
		if listsVendorTwice(stdout, root, goroot) {
			reasons = append(reasons, "needs go: "+vendorTwice)
		}
		if readsAhead(in, stdout) {
			reasons = append(reasons, "needs go: "+readAhead)
		}
		if len(reasons) > 1 && *seedsOnly != "" {
			check(fmt.Errorf("a seed with two reasons, of which the gate knows one:\n%s", in))
		}
		if len(reasons) > 0 {
			return strings.Join(reasons, "\nor\n")
		}
	}
	if !saw.wentOut && *seedsOnly == "" && answer != dropped && lacksInfo(in.files) {
		answer += "\nor\n" + downloads
	}
	return answer
}

// downloads is the answer of rgopls for an input that the go command
// asks the proxy about, or may ask.
const downloads = "needs go: a module that is not in the module cache"

// lacksInfo says whether the module cache has the files of a module
// and not the file that says when its version was made. The go command
// reads that file for a package it lists. It also loads packages ahead
// of the listing, in goroutines that race with it, and may read the
// file for a package that the listing never reaches. rgopls leaves
// every such input to the go command, so the answer of an input with
// such a module that the go command did not ask the proxy about is its
// own or that of rgopls, with a line "or" between the two. A seed has
// one answer: where the go command races, the seed says declined=.
func lacksInfo(files []file) bool {
	isFile := map[string]bool{}
	for _, f := range files {
		isFile[f.path] = true
	}
	for _, c := range cachedModules(files) {
		if !isFile["mc/cache/download/"+c.escaped+"/@v/"+c.version+".info"] {
			return true
		}
	}
	return false
}

// goLine finds the go line of a go.mod file that the go command took.
var goLine = regexp.MustCompile(`(?m)^[ \t]*go[ \t]+(\S+)`)

// usesVendor reports whether the go command builds from the vendor
// directory of the module that holds dir and rgopls leaves that to it:
// the module has one, not made for a workspace, and its go line says
// 1.14 or later and before 1.17, where the module's requirements are
// not the whole graph.
func usesVendor(dir string) bool {
	for {
		data, err := os.ReadFile(filepath.Join(dir, "go.mod"))
		if err == nil {
			info, err := os.Stat(filepath.Join(dir, "vendor"))
			line := goLine.FindSubmatch(data)
			return err == nil && info.IsDir() && line != nil && !vendorIsForWorkspace(dir) &&
				version.Compare("go"+string(line[1]), "go1.14") >= 0 &&
				version.Compare("go"+string(line[1]), "go1.17") < 0
		}
		if filepath.Dir(dir) == dir {
			return false
		}
		dir = filepath.Dir(dir)
	}
}

// vendorIsForWorkspace reports whether vendor/modules.txt in dir says
// on its first line that it is made for a workspace: Go's
// modulesTextIsForWorkspace, which reads 512 bytes.
func vendorIsForWorkspace(dir string) bool {
	data, _ := os.ReadFile(filepath.Join(dir, "vendor", "modules.txt"))
	if len(data) > 512 {
		data = data[:512]
	}
	line, _, _ := strings.Cut(string(data), "\n")
	annotations, ok := strings.CutPrefix(line, "## ")
	if !ok {
		return false
	}
	for entry := range strings.SplitSeq(annotations, ";") {
		if strings.TrimSpace(entry) == "workspace" {
			return true
		}
	}
	return false
}

// askedInVain matches the complaint of the go command about a replace
// line with a version that is not written in full, where no server
// tells its version fixer the full one. rgopls asks no server: the
// line is no error of its parser, and it leaves the line to the go
// command.
var askedInVain = regexp.MustCompile(`(?m)^go\.mod:\d+: replace \S+: (reading |module lookup disabled).*\n(\t.*\n)*`)

// reason is why rgopls does not answer where the go command fails with
// the complaint stderr.
func reason(stderr string) string {
	head, errors, isParse := strings.Cut(stderr, "go.mod:\n")
	switch {
	case strings.Contains(stderr, "go.mod file not found"):
		return "no go.mod file"
	case strings.Contains(stderr, "go.mod requires go >= "):
		return "go.mod asks for a newer Go"
	case isParse && strings.HasPrefix(head, "go: errors parsing "):
		errors = askedInVain.ReplaceAllString(errors, "")
		if errors == "" {
			return "the directive replace in go.mod"
		}
		return "go.mod does not parse: " + strings.TrimSuffix(errors, "\n")
	}
	if strings.Contains(stderr, "missing module declaration") || strings.Contains(stderr, "invalid module path") ||
		strings.Contains(stderr, "malformed module path") {
		return "the module path"
	}
	if stopsOverScan(stderr) {
		return filesStop
	}
	// What stops the go command after it has read go.mod is one reason
	// for rgopls: the go command meets these in an order of its own.
	for _, stop := range []string{
		"error loading go.mod", "updates to go.mod needed", "checksum mismatch", "malformed go.sum",
		"conflicting replacements", "used for two different module paths", "malformed tool path",
		"missing go.sum entry", "404 Not Found", " requires go >= ", "verifying ",
	} {
		if strings.Contains(stderr, stop) {
			return stops
		}
	}
	if strings.Contains(stderr, "go: inconsistent vendoring in ") {
		return stops
	}
	return "? " + stderr
}

// declaresOther is why rgopls leaves an input to the go command where
// the go command printed that the go.mod file of a module of the
// module cache declares another module path, or nothing: the go.mod
// file of the version it read, which is the replacement where a
// replace line names one.
func declaresOther(printed string) string {
	before, _, found := strings.Cut(printed, `: parsing go.mod:\n\tmodule declares its path as: `)
	if !found {
		return ""
	}
	start := strings.LastIndex(before, `"Err": "`)
	if start < 0 {
		return ""
	}
	release := before[start+len(`"Err": "`):]
	if _, replacement, isReplaced := strings.Cut(release, " (replaced by "); isReplaced {
		release = strings.TrimSuffix(replacement, ")")
	}
	return "the go.mod file of " + release
}

// dropped is the answer for an input that is not recorded.
const dropped = "dropped"

// stops is why rgopls does not answer where the go command stops over
// go.mod, go.sum or the module cache.
const stops = "go.mod, go.sum or the module cache stops the go command"

// vendors is why rgopls does not answer for a module that the go
// command builds from its vendor directory.
const vendors = "a vendor directory"

// unlistedTwice is why rgopls does not answer where two packages of the
// vendor directory are passed over, each with a warning.
const unlistedTwice = "two packages of the vendor directory that modules.txt does not list"

// A packageError is the go command's load.PackageError as it prints it.
type packageError struct {
	ImportStack []string
	Pos         string
	Err         string
}

// A listedModule is the go command's modinfo.ModulePublic, as far as it
// fills it for a package.
type listedModule struct {
	Path      string        `json:",omitempty"`
	Version   string        `json:",omitempty"`
	Replace   *listedModule `json:",omitempty"`
	Time      string        `json:",omitempty"`
	Main      bool          `json:",omitempty"`
	Indirect  bool          `json:",omitempty"`
	Dir       string        `json:",omitempty"`
	GoMod     string        `json:",omitempty"`
	GoVersion string        `json:",omitempty"`
	Error     *struct {
		Err string
	} `json:",omitempty"`
	Sum      string `json:",omitempty"`
	GoModSum string `json:",omitempty"`
}

// A listed is the go command's load.PackagePublic, as far as gopls asks
// for it, with the fields in the order the go command prints them.
type listed struct {
	Dir               string            `json:",omitempty"`
	ImportPath        string            `json:",omitempty"`
	Name              string            `json:",omitempty"`
	ForTest           string            `json:",omitempty"`
	Module            *listedModule     `json:",omitempty"`
	DepOnly           bool              `json:",omitempty"`
	GoFiles           []string          `json:",omitempty"`
	CgoFiles          []string          `json:",omitempty"`
	CompiledGoFiles   []string          `json:",omitempty"`
	IgnoredGoFiles    []string          `json:",omitempty"`
	IgnoredOtherFiles []string          `json:",omitempty"`
	CFiles            []string          `json:",omitempty"`
	CXXFiles          []string          `json:",omitempty"`
	MFiles            []string          `json:",omitempty"`
	HFiles            []string          `json:",omitempty"`
	FFiles            []string          `json:",omitempty"`
	SFiles            []string          `json:",omitempty"`
	SwigFiles         []string          `json:",omitempty"`
	SwigCXXFiles      []string          `json:",omitempty"`
	SysoFiles         []string          `json:",omitempty"`
	EmbedFiles        []string          `json:",omitempty"`
	Imports           []string          `json:",omitempty"`
	ImportMap         map[string]string `json:",omitempty"`
	Error             *packageError     `json:",omitempty"`
	DepsErrors        []*packageError   `json:",omitempty"`
	TestGoFiles       []string          `json:",omitempty"`
	TestImports       []string          `json:",omitempty"`
	XTestGoFiles      []string          `json:",omitempty"`
	XTestImports      []string          `json:",omitempty"`
}

// canonical is the answer of a go command that printed stdout and
// complained of stderr, without the two things that differ from run to
// run: the order of the errors of one package among
// the DepsErrors, which is that of a Go map, and the names of the files
// that the go command and the cgo tool made, which are in the cache.
func canonical(wentOut bool, stderr string, stdout []byte, cache string) string {
	var again, out bytes.Buffer
	declined := ""
	// copies has the packages without Go files that were built for a
	// test. The go command says of the first of two such copies of one
	// package that it has no Go files, and takes the second from its
	// cache without a word. rgopls leaves that to the go command.
	copies := map[string]bool{}
	twice := ""
	// cycles has the packages that their own test makes import
	// themselves, and forTest the packages built for a test, in the
	// order of the listing. The go command gives a package of the first
	// kind its error while it copies the package for another test, in
	// two goroutines, so the copy has that error in some runs and the
	// one from before in others. rgopls leaves that to the go command.
	cycles := map[string]bool{}
	var forTest []string
	// The go command answers with an error of a package or of a module
	// where go.sum has no line for a module. rgopls leaves that to it,
	// and every input for which the go command asked the proxy, whether
	// the listing shows what it failed to download or not.
	download, sums := wentOut, false
	owe := func(err string) {
		sums = sums || strings.Contains(err, "missing go.sum entry")
	}
	decoder := json.NewDecoder(bytes.NewReader(stdout))
	decoder.DisallowUnknownFields()
	for decoder.More() {
		var p listed
		check(decoder.Decode(&p))
		print := func(to *bytes.Buffer) {
			text, err := json.MarshalIndent(&p, "", "\t")
			check(err)
			to.Write(text)
			to.WriteString("\n")
		}
		print(&again)
		for _, e := range append([]*packageError{p.Error}, p.DepsErrors...) {
			if e != nil {
				owe(e.Err)
			}
		}
		if p.Module != nil && p.Module.Error != nil {
			owe(p.Module.Error.Err)
		}
		if p.ForTest == "" && p.Error != nil && p.Error.Err == "import cycle not allowed in test" {
			cycles[p.ImportPath] = true
		}
		if p.ForTest != "" {
			path, _, _ := strings.Cut(p.ImportPath, " ")
			forTest = append(forTest, path)
		}
		if p.ForTest != "" && len(p.GoFiles)+len(p.CgoFiles) == 0 {
			path, _, _ := strings.Cut(p.ImportPath, " ")
			if copies[path] && twice == "" {
				twice = "needs go: two test copies of " + path + " without Go files"
			}
			copies[path] = true
		}
		if p.Error != nil && len(p.Error.ImportStack) == 0 && declined == "" {
			// What the build of a package finds is left to the go
			// command by rgopls where it comes from a tool or a check
			// that rgopls does not have.
			// A package that is built for a test is named without the
			// test.
			path, _, _ := strings.Cut(p.ImportPath, " ")
			switch err := p.Error.Err; {
			case strings.Contains(err, `exec: "swig"`):
				declined = "needs go: SWIG files in " + path
			case strings.HasPrefix(err, "# ") && len(p.CgoFiles) > 0,
				strings.Contains(err, `exec: "gfortran"`) && len(p.CgoFiles) > 0:
				// The cgo tool or a compiler it needs refused the
				// package, or the machine has no Fortran compiler for
				// its Fortran files. rgopls says of such a package
				// only that the go command makes its compiled files,
				// so there is nothing to compare.
				declined = dropped
			}
		}
		key := func(e *packageError) []string {
			if len(e.ImportStack) == 0 {
				return []string{"", e.Err, e.Pos, e.Err, ""}
			}
			last := e.ImportStack[len(e.ImportStack)-1]
			return []string{"x", last, e.Pos, e.Err, strings.Join(e.ImportStack, "\x00")}
		}
		sort.SliceStable(p.DepsErrors, func(i, j int) bool {
			return slices.Compare(key(p.DepsErrors[i]), key(p.DepsErrors[j])) < 0
		})
		for i, name := range p.CompiledGoFiles {
			if strings.HasPrefix(name, cache) {
				p.CompiledGoFiles[i] = "<cgo>"
			}
		}
		for i, name := range p.GoFiles {
			if strings.HasPrefix(name, cache) {
				p.GoFiles[i] = "<testmain>"
			}
		}
		print(&out)
	}
	if !bytes.Equal(again.Bytes(), stdout) {
		check(fmt.Errorf("the recorder does not print as the go command does:\n%s\nagainst\n%s", again.Bytes(), stdout))
	}
	switch {
	case declined == dropped:
		return dropped
	case download:
		return downloads
	case sums:
		return "needs go: a module that go.sum has no line for"
	case twice != "":
		return twice
	}
	for _, path := range forTest {
		if cycles[path] {
			return "needs go: a test copy of " + path + ", whose own test has an import cycle"
		}
	}
	if declined != "" {
		return declined
	}
	return "exit 0\n" + stderr + "--\n" + out.String()
}
