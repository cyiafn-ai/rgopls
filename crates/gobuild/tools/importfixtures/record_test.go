// This file records what Go makes of a directory as a package, for the
// tests in src/tests to compare with. It is a test of the go command's
// package cmd/go/internal/modindex, because that is the only place from
// which the module index can be called: record.sh copies it there, in a
// copy of the Go tree, and runs it. Nothing builds it where it lies.
//
// A record is an input, a tab and Go's answer, each quoted by
// strconv.Quote. An input is:
//
//	build|index goos goarch cgo release tags tooltags
//	directory
//	name, newline, length, newline, content: once for each file
//
// The first word says who reads the directory: go/build, or the module
// index. A length of -1 stands for a link to a file that is not there,
// which cannot be opened.
//
// With RGOPLS_TREE set to a directory, the records are for every
// directory under it instead, as it is on disk. Such an input has the
// line "@disk" in place of the files, and the test that compares reads
// the same directory.
package modindex

import (
	"bufio"
	"errors"
	"fmt"
	"go/build"
	"go/scanner"
	"go/token"
	"math/rand"
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"testing"

	"cmd/go/internal/cfg"
	"cmd/go/internal/imports"
)

// The directory the records are read from, but for those of recUnsafeDir.
// It is part of the answers.
const recordDir = "/tmp/rgopls-gobuild/d"

func TestRgoplsRecord(t *testing.T) {
	path := os.Getenv("RGOPLS_OUT")
	if path == "" {
		t.Skip("RGOPLS_OUT is not set")
	}
	count, _ := strconv.Atoi(os.Getenv("RGOPLS_N"))
	seed, _ := strconv.ParseInt(os.Getenv("RGOPLS_SEED"), 10, 64)
	file, err := os.Create(path)
	if err != nil {
		t.Fatal(err)
	}
	out := bufio.NewWriter(file)
	records := 0
	recordIn := func(dir, context string, files []recFile) {
		recWrite(t, dir, files)
		for _, flavour := range recFlavours {
			answer := recAnswer(flavour, context, dir)
			if count == 0 && flavour == "comments" && answer == recPlain(context, dir) {
				// The gate's file may not grow past a megabyte, so it
				// leaves out the directories whose comments say nothing.
				continue
			}
			input := flavour + " " + context + "\n" + dir + "\n" + recEncode(files)
			fmt.Fprintf(out, "%s\t%s\n", strconv.Quote(input), strconv.Quote(answer))
			records++
		}
	}
	record := func(context string, files []recFile) { recordIn(recordDir, context, files) }
	if tree := os.Getenv("RGOPLS_TREE"); tree != "" {
		err := filepath.WalkDir(tree, func(dir string, entry os.DirEntry, err error) error {
			if err != nil || !entry.IsDir() {
				return err
			}
			for _, context := range recContexts[:3] {
				for _, flavour := range recFlavours {
					input := flavour + " " + context + "\n" + dir + "\n@disk"
					fmt.Fprintf(out, "%s\t%s\n", strconv.Quote(input), strconv.Quote(recAnswer(flavour, context, dir)))
					records++
				}
			}
			return nil
		})
		if err != nil {
			t.Fatal(err)
		}
		count = 0
	}
	for i, dir := range recDirs {
		if os.Getenv("RGOPLS_TREE") != "" {
			break
		}
		for j := range 3 {
			record(recContexts[(i+j)%len(recContexts)], dir)
		}
		record(recContexts[0], dir)
	}
	for _, dir := range recUnsafeDirs {
		if os.Getenv("RGOPLS_TREE") != "" {
			break
		}
		recordIn(recUnsafeDir, recContexts[0], dir)
	}
	for _, dir := range recScanDirs {
		if os.Getenv("RGOPLS_TREE") != "" {
			break
		}
		for _, context := range recLoaderContexts {
			record(context, dir)
		}
	}
	random := rand.New(rand.NewSource(seed))
	for records < count {
		dir := recMutateDir(random, recDirs[random.Intn(len(recDirs))])
		record(recContexts[random.Intn(len(recContexts))], dir)
	}
	// A quarter more, from the directories about the module loader.
	for records < count+count/4 {
		dir := recMutateDir(random, recScanDirs[random.Intn(len(recScanDirs))])
		record(recLoaderContexts[random.Intn(len(recLoaderContexts))], dir)
	}
	if err := errors.Join(out.Flush(), file.Close(), os.RemoveAll(filepath.Dir(recordDir))); err != nil {
		t.Fatal(err)
	}
	t.Logf("%d records", records)
}

// A recFile is one file of a directory. One without data that is
// dangling is a link to nothing.
type recFile struct {
	name     string
	data     string
	dangling bool
}

func recEncode(files []recFile) string {
	var b strings.Builder
	for _, file := range files {
		length := len(file.data)
		if file.dangling {
			length = -1
		}
		fmt.Fprintf(&b, "%s\n%d\n%s", file.name, length, file.data)
	}
	return b.String()
}

// recWrite makes the directory dir hold files and nothing else.
func recWrite(t *testing.T, dir string, files []recFile) {
	if err := os.RemoveAll(dir); err != nil {
		t.Fatal(err)
	}
	if err := os.MkdirAll(dir, 0o755); err != nil {
		t.Fatal(err)
	}
	for _, file := range files {
		path := filepath.Join(dir, file.name)
		var err error
		if file.dangling {
			err = os.Symlink("nothing-here", path)
		} else {
			err = os.WriteFile(path, []byte(file.data), 0o644)
		}
		if err != nil {
			t.Fatal(err)
		}
	}
}

// recContext is the build that a context line describes.
func recContext(line string) build.Context {
	words := strings.Fields(line)
	list := func(word string) []string {
		if word == "-" {
			return nil
		}
		return strings.Split(word, ",")
	}
	release, _ := strconv.Atoi(words[3])
	context := build.Context{
		GOOS:       words[0],
		GOARCH:     words[1],
		Compiler:   "gc",
		CgoEnabled: words[2] == "1",
		BuildTags:  list(words[4]),
		ToolTags:   list(words[5]),
	}
	for minor := 1; minor <= release; minor++ {
		context.ReleaseTags = append(context.ReleaseTags, "go1."+strconv.Itoa(minor))
	}
	return context
}

// recFlavours are the ways a directory is read: by go/build, by go/build
// with the import comments, and through the module index.
var recFlavours = []string{"build", "comments", "index"}

// recPlain is the package go/build makes of the directory dir when it
// does not ask for import comments.
func recPlain(contextLine, dir string) string {
	context := recContext(contextLine)
	return recDump(context.ImportDir(dir, 0))
}

// recAnswer is what Go makes of the directory dir, read the way flavour
// says: the package, and then what the module loader finds it to import.
func recAnswer(flavour, contextLine, dir string) string {
	context := recContext(contextLine)
	if flavour == "comments" {
		// Outside modules the go command reads a directory with go/build
		// and asks for the import comments. The module loader does not
		// run there.
		return recDump(context.ImportDir(dir, build.ImportComment))
	}
	if flavour == "build" {
		// The go command reads a directory with ImportDir and mode 0 in
		// module mode.
		p, err := context.ImportDir(dir, 0)
		return recDump(p, err) + recScan(context, func(tags map[string]bool) ([]string, []string, error) {
			return imports.ScanDir(dir, tags)
		})
	}
	raw := importRaw(dir, ".")
	module, decodeErr := fromBytes(dir, encodeModuleBytes([]*rawPackage{raw}))
	if decodeErr != nil {
		return "index: " + decodeErr.Error()
	}
	p, err := module.Package(".").Import(context, 0)
	return recDump(p, err) + recScan(context, module.Package(".").ScanDir)
}

// recScan is what scan, one of the two ScanDir functions of the module
// loader, finds a directory to import in the build of context. The
// imports are written as they are, also where they are not UTF-8.
func recScan(context build.Context, scan func(map[string]bool) ([]string, []string, error)) string {
	// The tags of imports.Tags, which reads them from the go command's
	// own build.
	tags := map[string]bool{context.GOOS: true, context.GOARCH: true, context.Compiler: true}
	if context.CgoEnabled {
		tags["cgo"] = true
	}
	for _, list := range [][]string{context.BuildTags, context.ToolTags, context.ReleaseTags} {
		for _, tag := range list {
			tags[tag] = true
		}
	}
	// The tag unix goes by the system of the go command's build.
	saved := cfg.BuildContext
	cfg.BuildContext = context
	defer func() { cfg.BuildContext = saved }()
	found, test, err := scan(tags)
	if err != nil {
		return "ScanError=" + recLossy(err.Error()) + "\n"
	}
	return fmt.Sprintf("Scan=%q Test=%q\n", found, test)
}

// recLossy is text with U+FFFD for each byte that is not UTF-8, which is
// how the JSON of go list shows it.
func recLossy(text string) string {
	return string([]rune(text))
}

// recDump writes down every part of a package that go list can print or
// that decides one of its errors.
func recDump(p *build.Package, err error) string {
	var b strings.Builder
	fmt.Fprintf(&b, "Name=%q BinaryOnly=%v\n", recLossy(p.Name), p.BinaryOnly)
	if p.ImportComment != "" {
		fmt.Fprintf(&b, "ImportComment=%q\n", p.ImportComment)
	}
	lists := []struct {
		name  string
		files []string
	}{
		{"GoFiles", p.GoFiles}, {"CgoFiles", p.CgoFiles}, {"IgnoredGoFiles", p.IgnoredGoFiles},
		{"InvalidGoFiles", p.InvalidGoFiles}, {"IgnoredOtherFiles", p.IgnoredOtherFiles},
		{"CFiles", p.CFiles}, {"CXXFiles", p.CXXFiles}, {"MFiles", p.MFiles}, {"HFiles", p.HFiles},
		{"FFiles", p.FFiles}, {"SFiles", p.SFiles}, {"SwigFiles", p.SwigFiles},
		{"SwigCXXFiles", p.SwigCXXFiles}, {"SysoFiles", p.SysoFiles},
		{"TestGoFiles", p.TestGoFiles}, {"XTestGoFiles", p.XTestGoFiles},
	}
	for _, list := range lists {
		if len(list.files) > 0 {
			fmt.Fprintf(&b, "%s=%q\n", list.name, list.files)
		}
	}
	declared := []struct {
		name   string
		texts  []string
		places map[string][]token.Position
	}{
		{"Imports", p.Imports, p.ImportPos}, {"TestImports", p.TestImports, p.TestImportPos},
		{"XTestImports", p.XTestImports, p.XTestImportPos},
		{"EmbedPatterns", p.EmbedPatterns, p.EmbedPatternPos},
		{"TestEmbedPatterns", p.TestEmbedPatterns, p.TestEmbedPatternPos},
		{"XTestEmbedPatterns", p.XTestEmbedPatterns, p.XTestEmbedPatternPos},
	}
	for _, list := range declared {
		if len(list.texts) == 0 {
			continue
		}
		b.WriteString(list.name + "=")
		for _, text := range list.texts {
			fmt.Fprintf(&b, " %q@%s", recLossy(text), recLossy(list.places[text][0].String()))
		}
		b.WriteString("\n")
	}
	// These two kinds of error are the ones go list treats in a way of
	// their own.
	var noGo *build.NoGoError
	var syntax scanner.ErrorList
	switch {
	case err == nil:
	case errors.As(err, &noGo):
		b.WriteString("NoGoError=" + recLossy(err.Error()) + "\n")
	case errors.As(err, &syntax):
		b.WriteString("ErrorList=" + recLossy(err.Error()) + "\n")
		for _, entry := range syntax {
			b.WriteString("\t" + recLossy(entry.Error()) + "\n")
		}
	default:
		b.WriteString("Error=" + recLossy(err.Error()) + "\n")
	}
	return b.String()
}

// recMutateDir returns dir after one to three random changes: an edit of a
// file, a new name for one, a file more or a file less.
func recMutateDir(random *rand.Rand, dir []recFile) []recFile {
	files := append([]recFile(nil), dir...)
	for range 1 + random.Intn(3) {
		if len(files) == 0 {
			files = append(files, recFile{name: "a.go", data: "package p\n"})
		}
		at := random.Intn(len(files))
		switch random.Intn(8) {
		case 0:
			files[at].name = recNames[random.Intn(len(recNames))]
		case 1:
			other := recDirs[random.Intn(len(recDirs))]
			if len(other) > 0 {
				files = append(files, other[random.Intn(len(other))])
			}
		case 2:
			files = append(files[:at:at], files[at+1:]...)
		default:
			if !files[at].dangling {
				files[at].data = recMutate(random, files[at].data)
			}
		}
	}
	// One file for each name: the last one wins, as on disk.
	byName := map[string]int{}
	var unique []recFile
	for _, file := range files {
		if at, ok := byName[file.name]; ok {
			unique[at] = file
			continue
		}
		byName[file.name] = len(unique)
		unique = append(unique, file)
	}
	return unique
}

// recMutate makes one to three random edits of text: a piece of the alphabet
// put in, a few bytes taken out, a piece put over what was there, or a
// line moved to another place.
func recMutate(random *rand.Rand, text string) string {
	out := []byte(text)
	for range 1 + random.Intn(3) {
		at := random.Intn(len(out) + 1)
		piece := recAlphabet[random.Intn(len(recAlphabet))]
		switch random.Intn(4) {
		case 0:
			out = append(out[:at:at], append([]byte(piece), out[at:]...)...)
		case 1:
			end := min(at+1+random.Intn(6), len(out))
			out = append(out[:at:at], out[end:]...)
		case 2:
			end := min(at+len(piece), len(out))
			out = append(out[:at:at], append([]byte(piece), out[end:]...)...)
		case 3:
			lines := strings.SplitAfter(string(out), "\n")
			from, to := random.Intn(len(lines)), random.Intn(len(lines))
			lines[from], lines[to] = lines[to], lines[from]
			out = []byte(strings.Join(lines, ""))
		}
	}
	return string(out)
}
