// Command gofixtures records what golang.org/x/tools/internal/expect makes
// of the files of the vendored marker tests and of mutated copies of their
// note comments.
//
// Usage, from this directory:
//
//	GOTOOLCHAIN=go1.27.0 GOFLAGS=-mod=mod go run . ../../../../third_party/gopls/marker/testdata 12 > /tmp/expect.tsv
//
// The number is how many broken copies of each file with notes are recorded.
// Each output line is a file name, the file's bytes in hex, and Go's answer:
// "ok" followed by one field per note, "err", or "panic" where Go crashes.
// The last line, on standard error, counts the notes of the files as they
// are, golden files left out: the number the Rust tests assert.
//
// With "-" in place of the directory, each line of standard input is a file
// name, a tab and the file's text as a Go string literal, and the output
// is Go's answer for each.
package main

import (
	"bufio"
	"bytes"
	"encoding/hex"
	"fmt"
	"go/token"
	"io/fs"
	"math"
	"math/rand"
	"os"
	"path/filepath"
	"regexp"
	"sort"
	"strconv"
	"strings"

	"golang.org/x/tools/internal/expect"
	"golang.org/x/tools/txtar"
)

// alphabet holds the bytes a mutation inserts: the ones the note grammar
// gives meaning to.
const alphabet = "(),=-\"`'\n\\@/* \tre0x9._;aé"

func main() {
	out := bufio.NewWriter(os.Stdout)
	defer out.Flush()
	if len(os.Args) == 2 && os.Args[1] == "-" {
		answerCases(out)
		return
	}
	mutations := 0
	if len(os.Args) == 3 {
		mutations, _ = strconv.Atoi(os.Args[2])
	}
	if mutations <= 0 {
		fmt.Fprintln(os.Stderr, "usage: gofixtures <marker testdata dir> <mutations per file> | gofixtures -")
		os.Exit(2)
	}
	rng := rand.New(rand.NewSource(1))
	notes := 0
	err := filepath.WalkDir(os.Args[1], func(path string, d fs.DirEntry, err error) error {
		if err != nil || d.IsDir() || !strings.HasSuffix(path, ".txt") {
			return err
		}
		data, err := os.ReadFile(path)
		if err != nil {
			return err
		}
		for _, file := range txtar.Parse(data).Files {
			result := record(out, file.Name, file.Data)
			if !strings.HasPrefix(file.Name, "@") {
				notes += strings.Count(result, "\t")
			}
			if !bytes.Contains(file.Data, []byte("@")) {
				continue
			}
			for range mutations {
				record(out, file.Name, mutate(rng, file.Data))
			}
		}
		return nil
	})
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	fmt.Fprintf(os.Stderr, "%d notes in the files as they are\n", notes)
}

// answerCases answers hand-written cases from standard input.
func answerCases(out *bufio.Writer) {
	lines := bufio.NewScanner(os.Stdin)
	for lines.Scan() {
		name, quoted, _ := strings.Cut(lines.Text(), "\t")
		text, err := strconv.Unquote(quoted)
		if err != nil {
			fmt.Fprintf(out, "%s\tbad literal: %v\n", name, err)
			continue
		}
		fmt.Fprintf(out, "%s\t%s\t%q\n", name, quoted, answer(name, []byte(text)))
	}
}

// mutate returns data with one to three small edits next to an '@'.
func mutate(rng *rand.Rand, data []byte) []byte {
	out := bytes.Clone(data)
	for range 1 + rng.Intn(3) {
		var marks []int
		for i, b := range out {
			if b == '@' {
				marks = append(marks, i)
			}
		}
		if len(marks) == 0 {
			return out
		}
		at := marks[rng.Intn(len(marks))] + rng.Intn(40) - 4
		at = max(0, min(at, len(out)))
		switch rng.Intn(3) {
		case 0:
			if at < len(out) {
				out = append(out[:at], out[at+1:]...)
			}
		case 1:
			b := alphabet[rng.Intn(len(alphabet))]
			out = append(out[:at], append([]byte{b}, out[at:]...)...)
		case 2:
			if at < len(out) {
				out[at] = alphabet[rng.Intn(len(alphabet))]
			}
		}
	}
	return out
}

func record(out *bufio.Writer, name string, data []byte) string {
	result := answer(name, data)
	fmt.Fprintf(out, "%s\t%s\t%s\n", name, hex.EncodeToString(data), result)
	return result
}

// answer formats the notes of one file, or "err" when Go rejects it.
func answer(name string, data []byte) (result string) {
	defer func() {
		// expect.Parse dereferences a nil file when a comment of an
		// unparsable file holds a broken note.
		if recover() != nil {
			result = "panic"
		}
	}()
	fset := token.NewFileSet()
	if data == nil {
		data = []byte{}
	}
	notes, err := expect.Parse(fset, name, data)
	if err != nil {
		return "err"
	}
	var b strings.Builder
	b.WriteString("ok")
	for _, note := range notes {
		offset := fset.Position(note.Pos).Offset
		fmt.Fprintf(&b, "\t%d %s", offset, note.Name)
		if note.Args != nil {
			b.WriteString(" (")
			for _, arg := range note.Args {
				b.WriteString(" " + value(arg))
			}
			b.WriteString(" )")
		}
		names := make([]string, 0, len(note.NamedArgs))
		for name := range note.NamedArgs {
			names = append(names, name)
		}
		sort.Strings(names)
		for _, name := range names {
			b.WriteString(" " + name + "=" + value(note.NamedArgs[name]))
		}
	}
	return b.String()
}

func value(arg any) string {
	switch arg := arg.(type) {
	case nil:
		return "nil"
	case bool:
		return fmt.Sprintf("b:%t", arg)
	case int64:
		return fmt.Sprintf("i:%d", arg)
	case float64:
		return fmt.Sprintf("f:%016x", math.Float64bits(arg))
	case string:
		return "s:" + hex.EncodeToString([]byte(arg))
	case expect.Identifier:
		return "id:" + string(arg)
	case *regexp.Regexp:
		return "re:" + hex.EncodeToString([]byte(arg.String()))
	}
	return fmt.Sprintf("?%T", arg)
}
