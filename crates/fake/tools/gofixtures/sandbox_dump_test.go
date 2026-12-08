// This file is part of rgopls, not of gopls. It is copied into gopls's
// internal/test/integration/fake (see ../../CLAUDE.md) and records what
// upstream's sandbox writes for small test archives.

package fake

import (
	"archive/zip"
	"bufio"
	"context"
	"fmt"
	"io"
	"io/fs"
	"maps"
	"os"
	"path/filepath"
	"slices"
	"strconv"
	"strings"
	"testing"

	"golang.org/x/tools/txtar"
)

// sandboxCases are archives as the marker tests write them: files under
// proxy/ are modules of the proxy, the rest is the working directory. The
// comment lists the directories to run "go list -mod=mod ./..." in.
var sandboxCases = []string{
	"-- go.mod --\nmodule example.com/a\n\ngo 1.18\n-- a.go --\npackage a\n",
	".\n-- go.mod --\nmodule example.com/a\n\ngo 1.18\n\nrequire example.com/dep v1.2.3\n" +
		"-- a.go --\npackage a\n\nimport _ \"example.com/dep\"\n\nconst Dir = \"$SANDBOX_WORKDIR/x\" // $SANDBOX_WORKDIR\n" +
		"-- proxy/example.com/dep@v1.2.3/go.mod --\nmodule example.com/dep\n\ngo 1.18\n" +
		"-- proxy/example.com/dep@v1.2.3/dep.go --\npackage dep\n\nconst Dir = \"$SANDBOX_WORKDIR\"\n",
	"one two\n-- one/go.mod --\nmodule example.com/one\n\ngo 1.18\n\nrequire (\n\texample.com/nomod v0.1.0\n\texample.com/other v0.1.0\n\texample.com/deep/mod/v2 v2.0.0\n)\n" +
		"-- one/one.go --\npackage one\n\nimport (\n\t_ \"example.com/deep/mod/v2/inner/pkg\"\n\t_ \"example.com/nomod\"\n\t_ \"example.com/other\"\n)\n" +
		"-- proxy/example.com/other@v0.1.0/other.go --\npackage other\n" +
		"-- proxy/example.com/nomod@v0.2.0/data/a@b.txt --\nan @ in a name\n" +
		"-- two/go.mod --\nmodule example.com/two\n\ngo 1.18\n\nrequire example.com/nomod v0.2.0\n" +
		"-- two/sub/two.go --\npackage sub\n\nimport _ \"example.com/nomod\"\n" +
		"-- proxy/example.com/nomod@v0.1.0/nomod.go --\npackage nomod // caf\xc3\xa9 \xe4\xb8\x96\n" +
		"-- proxy/example.com/nomod@v0.2.0/nomod.go --\npackage nomod\n\nconst V = 2\n" +
		"-- proxy/example.com/nomod@v0.2.0/data/empty.txt --\n" +
		"-- proxy/example.com/deep/mod/v2@v2.0.0/go.mod --\nmodule example.com/deep/mod/v2\n" +
		"-- proxy/example.com/deep/mod/v2@v2.0.0/inner/pkg/pkg.go --\npackage pkg\n",
	"-- a/b/c.txt --\nno newline at the end",
}

// tree writes one line for each file under root: its path below root and
// its content, or for a zip file the name and the content of each entry.
func tree(t *testing.T, root string) []string {
	var lines []string
	err := filepath.WalkDir(root, func(path string, entry fs.DirEntry, err error) error {
		if err != nil || entry.IsDir() {
			return err
		}
		rel := filepath.ToSlash(strings.TrimPrefix(path, root+"/"))
		if !strings.HasSuffix(path, ".zip") {
			data, err := os.ReadFile(path)
			if strings.HasSuffix(path, "/@v/list") {
				// Upstream writes the versions in the order of a Go map.
				versions := strings.Split(strings.TrimSuffix(string(data), "\n"), "\n")
				slices.Sort(versions)
				data = []byte(strings.Join(versions, "\n") + "\n")
			}
			lines = append(lines, fmt.Sprintf("file %s %q", rel, data))
			return err
		}
		archive, err := zip.OpenReader(path)
		if err != nil {
			return err
		}
		defer archive.Close()
		var entries []string
		for _, file := range archive.File {
			reader, err := file.Open()
			if err != nil {
				return err
			}
			data, err := io.ReadAll(reader)
			if err != nil {
				return err
			}
			entries = append(entries, fmt.Sprintf("zip %s %s %q", rel, file.Name, data))
		}
		slices.Sort(entries)
		lines = append(lines, entries...)
		return nil
	})
	if err != nil {
		t.Fatal(err)
	}
	return lines
}

// TestRgoplsDumpSandbox writes sandbox.tsv into the directory that
// RGOPLS_DUMP_DIR names.
func TestRgoplsDumpSandbox(t *testing.T) {
	dir := os.Getenv("RGOPLS_DUMP_DIR")
	if dir == "" {
		t.Skip("RGOPLS_DUMP_DIR is not set")
	}
	file, err := os.Create(filepath.Join(dir, "sandbox.tsv"))
	if err != nil {
		t.Fatal(err)
	}
	out := bufio.NewWriter(file)
	for _, content := range sandboxCases {
		archive := txtar.Parse([]byte(content))
		files := make(map[string][]byte)
		var proxy map[string][]byte
		for _, file := range archive.Files {
			if name, ok := strings.CutPrefix(file.Name, "proxy/"); ok {
				if proxy == nil {
					proxy = make(map[string][]byte)
				}
				proxy[name] = file.Data
			} else {
				files[file.Name] = file.Data
			}
		}
		root := t.TempDir()
		sandbox, err := NewSandbox(&SandboxConfig{RootDir: root, Files: files, ProxyFiles: proxy})
		if err != nil {
			t.Fatal(err)
		}
		var lines []string
		env := sandbox.GoEnv()
		for _, name := range slices.Sorted(maps.Keys(env)) {
			lines = append(lines, fmt.Sprintf("env %s=%s", name, env[name]))
		}
		lines = append(lines, tree(t, root)...)
		for _, dir := range strings.Fields(string(archive.Comment)) {
			_, err := sandbox.RunGoCommand(context.Background(), dir, "list", []string{"-mod=mod", "./..."}, []string{"GOWORK=off"}, true)
			if err != nil {
				t.Fatal(err)
			}
			sum, err := os.ReadFile(filepath.Join(root, "work", dir, "go.sum"))
			if err != nil {
				t.Fatal(err)
			}
			lines = append(lines, fmt.Sprintf("sum %s %q", dir, sum))
		}
		answer := strings.ReplaceAll(strings.Join(lines, "\n"), root, "$ROOT")
		fmt.Fprintf(out, "%s\t%s\n", strconv.Quote(content), strconv.Quote(answer))
		if err := sandbox.Close(); err != nil {
			t.Fatal(err)
		}
	}
	if err := out.Flush(); err != nil {
		t.Fatal(err)
	}
	if err := file.Close(); err != nil {
		t.Fatal(err)
	}
}
