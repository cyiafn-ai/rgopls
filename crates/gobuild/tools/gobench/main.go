// Command gobench times Go's go/build on the cases of examples/bench.rs
// and prints the same lines, through the Go twin of the stopwatch crate.
//
//	(cd crates/gobuild/tools/gobench && GOTOOLCHAIN=go1.27.0 go run . dir...)
//
// An argument is a directory, or a directory followed by /... for every
// directory of the tree under it, taken as one case. The build is linux
// on amd64 with cgo and no tags of the toolchain.
//
// disk/<dir> is ImportDir as it comes. memory/<dir> is ImportDir with the
// listing and the files held in memory. Neither looks for the import path
// of the directory, which the Rust program does not do either.
package main

import (
	"bytes"
	"fmt"
	"go/build"
	"io"
	"io/fs"
	"os"
	"path/filepath"
	"sort"
	"strings"

	"rgopls.local/stopwatch"
)

// dir is a directory and its files that are no directories.
type dir struct {
	path  string
	infos []fs.FileInfo
}

// context is the build every case is for.
func context() build.Context {
	ctxt := build.Default
	ctxt.GOOS = "linux"
	ctxt.GOARCH = "amd64"
	ctxt.CgoEnabled = true
	ctxt.BuildTags = nil
	ctxt.ToolTags = nil
	ctxt.GOPATH = ""
	// Without this, ImportDir looks for the import path of a directory
	// outside GOROOT by resolving symbolic links.
	ctxt.HasSubdir = func(root, dir string) (string, bool) { return "", false }
	return ctxt
}

// work is the work of a case: the files and the declarations of p.
func work(p *build.Package) int {
	lists := [][]string{
		p.GoFiles, p.CgoFiles, p.IgnoredGoFiles, p.InvalidGoFiles, p.IgnoredOtherFiles,
		p.CFiles, p.CXXFiles, p.MFiles, p.HFiles, p.FFiles, p.SFiles, p.SwigFiles,
		p.SwigCXXFiles, p.SysoFiles, p.TestGoFiles, p.XTestGoFiles,
		p.Imports, p.TestImports, p.XTestImports,
		p.EmbedPatterns, p.TestEmbedPatterns, p.XTestEmbedPatterns,
	}
	count := 0
	for _, list := range lists {
		count += len(list)
	}
	return count
}

// isDir says whether the entry of the directory at path is a directory.
// Like go/build, a link to a directory counts as one.
func isDir(path string, entry fs.DirEntry) bool {
	if entry.Type()&fs.ModeSymlink != 0 {
		info, err := os.Stat(filepath.Join(path, entry.Name()))
		return err == nil && info.IsDir()
	}
	return entry.IsDir()
}

// load reads path into memory, and with deep every directory under it,
// onto dirs and files.
func load(path string, deep bool, dirs *[]dir, files map[string][]byte) error {
	entries, err := os.ReadDir(path)
	if err != nil {
		return err
	}
	sort.Slice(entries, func(i, j int) bool { return entries[i].Name() < entries[j].Name() })
	loaded := dir{path: path}
	var below []string
	for _, entry := range entries {
		full := path + "/" + entry.Name()
		if isDir(path, entry) {
			below = append(below, full)
			continue
		}
		data, err := os.ReadFile(full)
		if err != nil {
			continue
		}
		info, err := os.Stat(full)
		if err != nil {
			continue
		}
		files[full] = data
		loaded.infos = append(loaded.infos, info)
	}
	*dirs = append(*dirs, loaded)
	if deep {
		for _, path := range below {
			if err := load(path, deep, dirs, files); err != nil {
				return err
			}
		}
	}
	return nil
}

func measure(argument string) error {
	root, deep := strings.CutSuffix(argument, "/...")
	root = strings.TrimRight(root, "/")
	var dirs []dir
	files := map[string][]byte{}
	if err := load(root, deep, &dirs, files); err != nil {
		return err
	}
	name := filepath.Base(root)
	disk := context()
	stopwatch.Report("disk/"+name, func() int {
		count := 0
		for _, dir := range dirs {
			p, _ := disk.ImportDir(dir.path, 0)
			count += work(p)
		}
		return count
	})
	listed := map[string][]fs.FileInfo{}
	for _, dir := range dirs {
		listed[dir.path] = dir.infos
	}
	memory := context()
	memory.IsDir = func(path string) bool { return true }
	memory.ReadDir = func(path string) ([]fs.FileInfo, error) { return listed[path], nil }
	memory.OpenFile = func(path string) (io.ReadCloser, error) {
		return io.NopCloser(bytes.NewReader(files[path])), nil
	}
	stopwatch.Report("memory/"+name, func() int {
		count := 0
		for _, dir := range dirs {
			p, _ := memory.ImportDir(dir.path, 0)
			count += work(p)
		}
		return count
	})
	return nil
}

func main() {
	for _, argument := range os.Args[1:] {
		if err := measure(argument); err != nil {
			fmt.Fprintln(os.Stderr, err)
			os.Exit(1)
		}
	}
}
