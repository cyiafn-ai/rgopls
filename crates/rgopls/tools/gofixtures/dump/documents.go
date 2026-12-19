package main

import (
	"encoding/json"
	"fmt"
	"math/rand"
	"os"
	"path/filepath"
	"strings"
)

// place stands in a step for the directory that the gopls of the
// session runs in, and in what gopls sends for the path of it.
const place = "$DIR"

// above stands in what gopls sends for the directory that holds the
// one of the session, and the directory bin that is its PATH.
const above = "$HOME"

// furnish makes the directory ws with the files every session finds
// there: b.txt, the empty directory sub, a module in mod and a
// workspace of one module in work. The test in
// src/serve/tests/places.rs makes the same.
func furnish(ws string) {
	files := map[string]string{
		"b.txt":         "one\ntwo\n",
		"sub/":          "",
		"mod/go.mod":    "module example.com/mod\n\ngo 1.27\n",
		"mod/a.go":      "package mod\n",
		"work/go.work":  "go 1.27\n\nuse ./m\n",
		"work/m/go.mod": "module example.com/m\n\ngo 1.27\n",
		"work/m/m.go":   "package m\n",
		// A go.mod that is no go.mod, one without a module, and one
		// below another.
		"bad/go.mod":     "module example.com/bad\n\nrequire (\n",
		"nomod/go.mod":   "go 1.27\n",
		"two/go.mod":     "module example.com/two\n",
		"two/in/go.mod":  "module example.com/two/in\n",
		"two/in/go.sum":  sumsOnDisk,
		"wbad/go.work":   "use (\n",
		"wmiss/go.work":  "go 1.27\n\nuse (\n\t./gone\n\t./m\n)\n",
		"wmiss/m/go.mod": "module example.com/wm\n",
		"wout/in/go.mod": "module example.com/wout\n",
		"wout/in/a/a.go": "package a\n",
		"wout/go.work":   "use ./in\n",
		// A workspace of two modules, one of them without a name.
		"w2/go.work":  "use (\n\t./a\n\t./b\n)\n",
		"w2/a/go.mod": "module example.com/w2a\n",
		"w2/b/go.mod": "go 1.27\n",
		// A package under the src of a GOPATH.
		"src/g/g.go": "package g\n",
		// A directory with the name of a module file.
		"dirmod/go.mod/": "",
		// Workspaces: one that uses two directories that are not
		// there, one whose first module file is a directory and whose
		// second does not parse, one that uses a file, one that uses
		// nothing, and a module beside the one a workspace uses.
		"wtwo/go.work": "use (\n\t./one\n\t./two\n)\n",
		"wdir/go.work": "use (\n\t./d\n\t./p\n)\n",
		// A module whose packages have errors of the type checker.
		"typed/go.mod":           "module example.com/typed\n\ngo 1.27\n",
		"typed/a.go":             typedA,
		"typed/b.go":             typedB,
		"typed/sub/s.go":         typedSub,
		"typed/use/u.go":         typedUse,
		"typed/syn/x.go":         typedSynX,
		"typed/syn/y.go":         typedSynY,
		"typed/in/go.mod":        "module far.example\n",
		"typed/in/in.go":         typedIn,
		"typed/a_test.go":        typedTest,
		"typed/unsafe/unsafe.go": "package unsafe\n",
		"typed/testdata/t/t.go":  "package t\n\nvar X int = \"x\"\n",
		// A module to find definitions in, with files that stand in
		// for Go's builtin and unsafe packages.
		"defs/go.mod":             "module example.com/defs\n\ngo 1.27\n",
		"defs/d.go":               defsD,
		"defs/e.go":               defsE,
		"defs/d_test.go":          defsTest,
		"defs/a.s":                defsAsm,
		"defs/b.s":                defsAsmMore,
		"defs/lib/l.go":           defsLib,
		"defs/lib/m.go":           defsLibMore,
		"defs/in/in.go":           defsIn,
		"defs/f.txt":              "text\n",
		"defs/builtin/builtin.go": defsBuiltin,
		"defs/unsafe/unsafe.go":   defsUnsafe,
		// Packages that stand in for those of Go's library whose
		// dropped errors gopls lets pass, which the go command lists
		// only in sessions about inlay hints.
		"defs/std/bytes/s.go":        hintedStd["bytes"],
		"defs/std/fmt/s.go":          hintedStd["fmt"],
		"defs/std/hash/maphash/s.go": hintedStd["hash/maphash"],
		"defs/std/io/s.go":           hintedStd["io"],
		"defs/std/strings/s.go":      hintedStd["strings"],
		"wdir/d/go.mod/":             "",
		"wdir/p/go.mod":              "module example.com/p\n\nrequire (\n",
		"wfile/go.work":              "use ./f\n",
		"wfile/f":                    "x\n",
		"wempty/go.work":             "go 1.27\n",
		"wout/other/go.mod":          "module example.com/other\n",
		// A module with files to fold: one that folds, one with a
		// syntax error, a text file and a directory with the name of
		// a Go file.
		"fold/go.mod":  "module example.com/fold\n\ngo 1.27\n",
		"fold/f.go":    foldedOnDisk,
		"fold/bad.go":  foldedBroken,
		"fold/f.txt":   foldedOnDisk,
		"fold/dir.go/": "",
		// A go.mod with a byte that is not UTF-8 before what Go's
		// printer changes: Go's diff counts the byte as three.
		"fold/testdata/go.mod": "module   example.com/t // \xff\n\ngo   1.27\n",
	}
	// The folders to find references in.
	for name, text := range refsFiles() {
		files[name] = text
	}
	// The folder to rename packages in.
	for name, text := range movesFiles() {
		files[name] = text
	}
	for name, text := range files {
		path := filepath.Join(ws, filepath.FromSlash(name))
		if strings.HasSuffix(name, "/") {
			if err := os.MkdirAll(path, 0o755); err != nil {
				panic(err)
			}
			continue
		}
		if err := os.MkdirAll(filepath.Dir(path), 0o755); err != nil {
			panic(err)
		}
		if err := os.WriteFile(path, []byte(text), 0o644); err != nil {
			panic(err)
		}
	}
}

// sumsOnDisk is what the file go.sum of the module two/in holds.
const sumsOnDisk = "example.com/x v1.0.0 h1:x\n"

// quote is text as a JSON string.
func quote(text string) string {
	quoted, err := json.Marshal(text)
	if err != nil {
		panic(err)
	}
	return string(quoted)
}

// in is the URI of the file name in the directory of the session.
func in(name string) string { return "file://" + place + "/" + name }

// opened is a didOpen of the file name in the language lang.
func opened(id any, name, lang string, version int, text string) step {
	return call(id, "textDocument/didOpen", fmt.Sprintf(`{"textDocument":{"uri":%q,"languageId":%q,"version":%d,"text":%s}}`,
		in(name), lang, version, quote(text)))
}

// whole is a content change that replaces the text of a file.
func whole(text string) string { return `{"text":` + quote(text) + `}` }

// span is a content change that replaces a range of a file.
func span(line, char, toLine, toChar int, text string) string {
	return fmt.Sprintf(`{"range":{"start":{"line":%d,"character":%d},"end":{"line":%d,"character":%d}},"text":%s}`,
		line, char, toLine, toChar, quote(text))
}

// edited is a didChange of the file name with the content changes.
func edited(id any, name string, version int, changes ...string) step {
	return call(id, "textDocument/didChange", fmt.Sprintf(`{"textDocument":{"uri":%q,"version":%d},"contentChanges":[%s]}`,
		in(name), version, strings.Join(changes, ",")))
}

// saved is a didSave of the file name, with the text if one is given.
func saved(id any, name string, text ...string) step {
	with := ""
	if len(text) > 0 {
		with = `,"text":` + quote(text[0])
	}
	return call(id, "textDocument/didSave", fmt.Sprintf(`{"textDocument":{"uri":%q}%s}`, in(name), with))
}

// shut is a didClose of the file name.
func shut(id any, name string) step {
	return call(id, "textDocument/didClose", fmt.Sprintf(`{"textDocument":{"uri":%q}}`, in(name)))
}

// onDisk is a didChangeWatchedFiles that says each of the files names
// was changed on disk.
func onDisk(id any, names ...string) step {
	events := make([]string, len(names))
	for i, name := range names {
		events[i] = fmt.Sprintf(`{"uri":%q,"type":%d}`, in(name), 1+i%3)
	}
	return call(id, "workspace/didChangeWatchedFiles", `{"changes":[`+strings.Join(events, ",")+`]}`)
}

// folder is a workspace folder as an editor writes one.
func folder(uri, name string) string { return fmt.Sprintf(`{"uri":%q,"name":%q}`, uri, name) }

// moved is a didChangeWorkspaceFolders with the folders that came and
// those that went, each a list with commas between.
func moved(id any, added, removed string) step {
	return call(id, "workspace/didChangeWorkspaceFolders", `{"event":{"added":[`+added+`],"removed":[`+removed+`]}}`)
}

// plain starts a session with an editor that announces nothing, so
// gopls neither asks it for settings nor registers anything.
func plain(steps ...step) []step {
	return append([]step{call("i", "initialize", `{"capabilities":{}}`), initialized}, steps...)
}

// documentSeeds are sessions about the files an editor has open. The
// gopls of the recorder finds no go command, so it never has a view of
// a folder: every didOpen tries to make one of the directory of the
// file and tells the user that it failed, and what is left is the
// part of gopls that keeps the text of each open file.
func documentSeeds() [][]step {
	const (
		a     = "package a\n"
		loud  = `{"verboseWorkDoneProgress":true}`
		asks  = `"workspace":{"configuration":true}`
		token = `"window":{"workDoneProgress":true}`
	)
	done := func(id int) step { return result(id, "null") }
	stop := call("s", "shutdown")
	return [][]step{
		// A file from open to close. The first change of a file fails
		// for want of a view, after the text was changed.
		plain(opened(1, "a.go", "go", 1, a), edited(2, "a.go", 2, whole("package b\n")), edited(3, "a.go", 3, whole("package ccc\n")),
			saved(4, "a.go"), saved(5, "a.go", "package ccc\n"), saved(6, "a.go", "package d\n"), shut(7, "a.go"), shut(8, "a.go"), stop),
		plain(note("textDocument/didOpen", `{"textDocument":{"uri":"`+in("a.go")+`","languageId":"go","version":1,"text":"package a"}}`),
			note("textDocument/didChange", `{"textDocument":{"uri":"`+in("a.go")+`","version":2},"contentChanges":[{"text":"package b"}]}`),
			note("textDocument/didChange", `{"textDocument":{"uri":"`+in("a.go")+`","version":3},"contentChanges":[{"text":"package c"}]}`),
			note("textDocument/didSave", `{"textDocument":{"uri":"`+in("a.go")+`"}}`), note("textDocument/didClose", `{"textDocument":{"uri":"`+in("a.go")+`"}}`)),
		// A file that is no Go file has nothing wrong with it.
		plain(opened(1, "go.mod", "go.mod", 4, "module x\n"), edited(2, "go.mod", 5, whole("module y\n")), edited(3, "go.mod", 6, whole("module z\n")),
			saved(4, "go.mod"), shut(5, "go.mod")),
		// Nothing but didOpen works on a file that is not open, and a
		// change without content changes on none.
		plain(edited(1, "a.go", 2), edited(2, "a.go", 2, whole(a)), saved(3, "a.go"), saved(4, "a.go", a), shut(5, "a.go"),
			opened(6, "a.go", "go", 1, a), edited(7, "a.go", 2), edited(8, "b.go", 2, whole(a)), saved(9, "b.go"), shut(10, "b.go")),
		// Changes of ranges to a file that is not open are made to the
		// file on disk, and then refused.
		plain(edited(1, "a.go", 2, span(0, 0, 0, 0, "x")), edited(2, "b.txt", 2, span(1, 0, 1, 3, "2")), edited(3, "b.txt", 2, span(7, 0, 7, 0, "")),
			edited(4, "b.txt", 2, span(0, 4, 0, 0, "")), edited(5, "b.txt", 2, span(0, 0, 0, 1, "O"), whole("x")),
			edited(6, "b.txt", 2, span(2, 0, 2, 0, "three\n"), span(3, 0, 3, 0, "four")), edited(7, "b.txt", 2, span(2, 1, 2, 1, "")),
			edited(8, "sub", 2, span(0, 0, 0, 0, "")), edited(9, "b.txt", 2, `{"text":"x","rangeLength":3}`), edited(10, "sub/none/c.go", 2, span(0, 0, 0, 0, ""))),
		// Changes of ranges to an open file: one, several that each
		// read the text the one before left, and one that fails and
		// leaves the text as it was.
		plain(opened(1, "a.go", "go", 1, "package  aa\n"), edited(2, "a.go", 2, span(0, 9, 0, 11, "b")),
			edited(3, "a.go", 3, span(0, 9, 0, 10, "dd"), span(0, 0, 0, 0, "// x\n")),
			edited(4, "a.go", 4, span(1, 9, 1, 11, "e"), span(5, 0, 5, 0, "")), edited(5, "a.go", 5, span(1, 3, 1, 0, "")),
			edited(6, "a.go", 6, span(0, 0, 0, 1, ""), whole("x")), edited(7, "a.go", 7, `{"text":"x","rangeLength":0}`),
			edited(8, "a.go", 8, span(2, 0, 2, 0, "\nvar x int\n")), saved(9, "a.go", "// x\npackage  dd\n\nvar x int\n"), shut(10, "a.go")),
		// Columns count UTF-16 code units, and a line ends at \n.
		plain(opened(1, "a.go", "go", 1, "package caf\u00e9 // \U0001d49c\u00e9\r\nvar x = 1\r\n"), edited(2, "a.go", 2, span(0, 12, 0, 12, "s")),
			edited(3, "a.go", 3, span(0, 17, 0, 19, "A"), span(1, 0, 1, 3, "const")), edited(4, "a.go", 4, span(0, 18, 0, 19, "")),
			edited(5, "a.go", 5, span(0, 99, 0, 99, "")), edited(6, "a.go", 6, span(1, 12, 2, 0, "\n")), saved(7, "a.go", "package caf\u00e9s // A\u00e9\r\nconst x = 1\n")),
		// Opening an open file again replaces it.
		plain(opened(1, "a.go", "go", 1, a), opened(2, "a.go", "go", 7, "package  aa\n"), edited(3, "a.go", 8, whole("package  b\n")),
			opened(4, "a.go", "x", 2, "package c\n"), edited(5, "a.go", 3, whole("package  d\n")), shut(6, "a.go"), shut(7, "a.go")),
		// The version is told with the diagnostics, unless it is 0.
		plain(opened(1, "a.go", "go", 0, a), opened(2, "b.go", "go", -5, a), edited(3, "a.go", 0, whole(a)), edited(4, "a.go", 0, whole(a)),
			edited(5, "a.go", 2147483647, whole(a)), edited(6, "a.go", -2147483648, whole(a)), edited(7, "a.go", 1, whole(a))),
		// What is wrong with a Go file that no view holds is said at its
		// package name, when the parser finds one.
		plain(opened(1, "a.go", "go", 1, "package"), opened(2, "a.go", "go", 2, ""), opened(3, "a.go", "go", 3, "// c\n\npackage d;import"),
			opened(4, "a.go", "go", 4, "\ufeffpackage caf\u00e9 // x\n"), opened(5, "a.go", "go", 5, "package _"), opened(6, "a.go", "go", 6, "/* a")),
		plain(opened(1, "a.go", "go", 1, "package a\n#"), opened(2, "a.go", "go", 2, "package 5"), opened(3, "a.go", "go", 3, "\x00package a"),
			opened(4, "a.go", "go", 4, "//go:build x\n\n/* y\n*/ package\tlong_name1 /* z */ ; import \"x\"; func"),
			opened(5, "a.go", "go", 5, "package a; import (\"x\"; 5; 6; 7; 8; 9; 10; 11; 12; 13; 14; 15; 16)"), opened(6, "a.go", "go", 6, "package\r\n\r\n\ta\r\n")),
		plain(opened(1, "a.go", "go", 1, "package a.b"), opened(2, "a.go", "go", 2, "package a b"), opened(3, "a.go", "go", 3, "package a\nimport"),
			opened(4, "a.go", "go", 4, "x package a"), opened(5, "a.go", "go", 5, "package \U0001d49c\u00e9x"), opened(6, "a.go", "go", 6, "package a\ufffd")),
		// Whether a file is a Go file is read from its name.
		plain(opened(1, "x.txt", "go", 1, a), opened(2, "y.go", "x", 1, a), opened(3, "z.GO", "go", 1, a), opened(4, ".go", "", 1, a),
			opened(5, "sub", "go", 1, a), opened(6, "w.go.x", "go", 1, a)),
		// Files changed on disk: each is diagnosed anew, an open one
		// with its version.
		plain(onDisk(1, "q.go", "z.go", "a.go", "m.go", "q.go", "b.txt"), onDisk(2, "q.go"), call(3, "workspace/didChangeWatchedFiles", `{"changes":[]}`),
			opened(4, "a.go", "go", 3, a), onDisk(5, "a.go", "z.go"), shut(6, "a.go"), onDisk(7, "a.go"),
			call(8, "workspace/didChangeWatchedFiles", `{"changes":[{"uri":"`+in("a.go")+`","type":9},{"uri":"`+in("b.go")+`"}]}`)),
		// gopls remembers which view holds each file it was told of,
		// also that none does, and takes a directory it remembers for
		// a folder that has a view: a file in it is opened without
		// one more try at a view. Opening or closing a file, and a
		// go.mod or go.work changed on disk or saved, make it forget.
		plain(onDisk(1, "sub"), opened(2, "sub/a.go", "go", 1, a), opened(3, "sub/b.go", "go", 1, a), onDisk(4, "sub", "go.mod"), opened(5, "sub/c.go", "go", 1, a),
			onDisk(6, "sub"), onDisk(7, "go.mod"), opened(8, "sub/d.go", "go", 1, a)),
		plain(onDisk(1, "sub"), onDisk(2, "sub/go.work"), opened(3, "sub/a.go", "go", 1, a), onDisk(4, "sub"), shut(5, "sub/a.go"), opened(6, "sub/a.go", "go", 1, a),
			opened(7, "go.mod", "go.mod", 1, ""), onDisk(8, "sub", "x.mod"), saved(9, "go.mod"), opened(10, "sub/b.go", "go", 1, a)),
		plain(opened(1, "go.work", "go.work", 1, ""), onDisk(2, "sub"), saved(3, "go.work"), opened(4, "sub/a.go", "go", 1, a)),
		// Nothing else makes it forget: a file that is saved, changed,
		// or changed on disk, and the end of the session does.
		plain(opened(1, "a.go", "go", 1, a), onDisk(2, "sub"), saved(3, "a.go"), edited(4, "a.go", 2, whole(a)), edited(5, "a.go", 3, span(0, 8, 0, 9, "b")),
			onDisk(6, "sub/x.go", "a.go"), opened(7, "sub/a.go", "go", 1, a)),
		plain(onDisk(1, "sub"), stop, opened(2, "sub/a.go", "go", 1, a)),
		// A file is a go.mod by the last element of its path, which
		// is not what its URI ends in. Each is read once.
		plain(onDisk(1, "go.mod/"), onDisk(2, "go.sum", "go.work.sum", "x", "go.work/"), onDisk(3, "go.sum", "sub/go.mod", "go.work.sum", "go.work//"),
			onDisk(4, "b.txt/go.mod"), onDisk(5, "xgo.mod"), onDisk(6, "go.mod", "go.sum", "go.sum", "go.mod")),
		plain(onDisk(1, "sub"), onDisk(2, "go.mod/"), opened(3, "sub/a.go", "go", 1, a), onDisk(4, "sub"), onDisk(5, "xgo.mod"), opened(6, "sub/b.go", "go", 1, a)),
		// A go.mod that is saved is read from disk before gopls looks
		// whether it is open, and not after shutdown.
		plain(saved(1, "go.mod"), saved(2, "sub/go.work"), saved(3, "go.sum"), stop, saved(4, "go.mod"), onDisk(5, "go.mod")),
		plain(opened(1, "", "go", 1, a), opened(2, "a.go", "go", 1, a), opened(3, "sub", "go", 1, a), opened(4, "sub/a.go", "go", 1, a),
			opened(5, "sub/../a.go", "go", 1, a), onDisk(6, "sub/.."), opened(7, "b.go", "go", 1, a), onDisk(8, "sub/x/../../"), opened(9, "b.go", "go", 1, a)),
		// A URI is kept as it is written: the same file under another
		// name is another file.
		plain(opened(1, "sub/../a.go", "go", 1, a), edited(2, "a.go", 2, whole(a)), edited(3, "sub/../a.go", 2, whole("package b\n")),
			edited(4, "sub/../a.go", 3, whole("package c\n")), shut(5, "a.go"), shut(6, "sub/../a.go")),
		// A file whose change failed for want of a view is diagnosed
		// with the next file that is.
		plain(opened(1, "a.go", "go", 1, a), opened(2, "b.go", "go", 1, a), edited(3, "a.go", 2, whole("package aa\n")),
			edited(4, "b.go", 2, whole("package bb\n")), edited(5, "b.go", 3, whole("package bbb\n")), onDisk(6, "a.go"), onDisk(7, "c.go")),
		plain(opened(1, "a.go", "go", 1, a), edited(2, "a.go", 2, whole("package aa\n")), shut(3, "a.go"), opened(4, "a.go", "go", 5, a),
			edited(5, "a.go", 6, whole("package aa\n"))),
		// After shutdown nothing is changed, and a didOpen still tries
		// a view first.
		plain(opened(1, "a.go", "go", 1, a), stop, opened(2, "b.go", "go", 1, a), edited(3, "a.go", 2, whole(a)), edited(4, "a.go", 2),
			saved(5, "a.go"), shut(6, "a.go"), onDisk(7, "a.go"), edited(8, "b.txt", 2, span(9, 0, 9, 0, ""))),
		// Each change finds its range in the text that the changes
		// before it left, whether they came one by one or in one
		// message, and a column counts UTF-16 code units. The save
		// tells what the text is in the end.
		plain(opened(1, "a.go", "go", 1, a), edited(2, "a.go", 2, span(0, 0, 0, 0, "// \xc3\xa9\xf0\x9f\x98\x80\n\n")), edited(3, "a.go", 3, span(2, 8, 2, 9, "bc")),
			edited(4, "a.go", 4, span(0, 4, 0, 6, "\nX\r\n")), edited(5, "a.go", 5, span(4, 8, 4, 10, "d"), span(1, 0, 2, 0, ""), span(3, 8, 3, 9, "\xc3\xa9")),
			edited(6, "a.go", 6, span(3, 8, 3, 9, "e\nvar x int")), saved(7, "a.go", "// \xc3\xa9\n\n\npackage e\nvar x int\n"), edited(8, "a.go", 7, span(5, 0, 5, 1, ""))),
		// The first of several changes needs a range too. A saved text
		// is compared with the open one byte for byte.
		plain(opened(1, "a.go", "go", 1, a), edited(2, "a.go", 2, whole("x"), span(0, 0, 0, 0, "y")), edited(3, "a.go", 3, whole("x"), whole("y")),
			saved(4, "a.go", "package b\n"), saved(5, "a.go", a)),
		// The name of the package is looked for with every error
		// reported: a parser that gives up after ten of them has no
		// name left for a file with more bad imports than that. A
		// file is a Go file by the four last bytes of its URI. A
		// path with a NUL byte is no file.
		plain(opened(1, "a.go", "go", 1, a+strings.Repeat("import 1\n", 15)), opened(2, "nogo", "go", 1, a), opened(3, "a.GO", "go", 1, a),
			edited(4, "a%00.txt", 2, span(0, 0, 0, 0, "x")), onDisk(5, "a%00/go.mod")),
		// Before initialized there is no view to add, and the first
		// thing gopls does with files makes it watch them. A refusal
		// to watch is logged after a didOpen and is the answer to
		// anything else.
		{opened(1, "a.go", "go", 1, a), done(1), opened(2, "b.go", "go", 1, a), edited(3, "a.go", 2, whole(a)), edited(4, "a.go", 3, whole(a))},
		{opened(1, "a.go", "go", 1, a), refusal(1, 7, "no watching"), opened(2, "b.go", "go", 1, a), onDisk(3, "a.go")},
		{onDisk(1, "a.go"), done(1), onDisk(2, "a.go")},
		{onDisk(1, "a.go"), refusal(1, 7, "no <watching>"), onDisk(2, "a.go"), shut(3, "a.go")},
		{call("i", "initialize", `{"capabilities":{}}`), opened(1, "a.go", "go", 1, a), onDisk(2, "a.go"), initialized, opened(3, "a.go", "go", 2, a)},
		{call("i", "initialize", `{"capabilities":{"workspace":{"didChangeWatchedFiles":{"dynamicRegistration":true}}}}`), onDisk(2, "a.go"), done(1),
			opened(3, "a.go", "go", 1, a), initialized, opened(4, "a.go", "go", 2, a)},
		// An editor that answers questions is asked for the settings
		// of the folder. What gopls refuses of them is shown, and none
		// of them outlives the try.
		configured("{}", asks, initialized, opened(1, "a.go", "go", 1, a), result(1, `[{"hoverKind":"x"}]`), opened(2, "b.go", "go", 1, a), result(2, "[]"), stop),
		configured("{}", asks, initialized, opened(1, "a.go", "go", 1, a), refusal(1, 7, "no <settings>"), opened(2, "b.go", "go", 1, a), result(2, "5"), stop),
		configured("{}", asks, initialized, opened(1, "a.go", "go", 1, a), result(1, `[{"verboseWorkDoneProgress":true},{"hoverKind":"y"},null]`),
			edited(2, "a.go", 2, whole(a)), edited(3, "a.go", 3, whole(a)), changed, result(2, "[]")),
		configured("{}", asks, initialized, opened(1, "a.go", "go", 1, a), call("c", "$/cancelRequest", `{"id":1}`), edited(2, "a.go", 2, whole(a))),
		configured("{}", asks, opened(1, "a.go", "go", 1, a), initialized, opened(2, "a.go", "go", 2, a), result(1, `[{"hoverKind":"z"}]`)),
		// With the setting gopls tells of the diagnosis after each
		// change to the files, and of the load of the folder a didOpen
		// tries. The work of a try is told with or without it.
		configured(loud, "", initialized, opened(1, "a.go", "go", 1, a), edited(2, "a.go", 2, whole(a)), edited(3, "a.go", 3, whole(a)), edited(4, "a.go", 4),
			saved(5, "a.go"), onDisk(6, "a.go"), shut(7, "a.go"), shut(8, "a.go"), stop, shut(9, "a.go")),
		configured(loud, token, initialized, done(1), done(2), opened(1, "a.go", "go", 1, a), done(3), done(4), done(5),
			edited(2, "a.go", 2, whole(a)), done(6), edited(3, "a.go", 3, whole(a)), done(7), saved(5, "a.go"), done(8), shut(4, "a.go"), done(9), stop),
		configured(loud, token, initialized, done(1), done(2), opened(1, "a.go", "go", 1, a), refusal(3, 7, "no"), refusal(4, 7, "no"), refusal(5, 7, "no"),
			onDisk(2, "a.go"), refusal(6, 7, "no"), stop, opened(3, "b.go", "go", 1, a), done(7), done(8), done(9)),
		configured("{}", token, initialized, opened(1, "a.go", "go", 1, a), done(1), opened(2, "a.go", "go", 2, a), refusal(2, 7, "no <token>"),
			edited(3, "a.go", 3, whole(a)), stop),
		configured(loud, token+","+asks, initialized, done(1), done(2), opened(1, "a.go", "go", 1, a), done(3), done(4), result(5, `[{"hoverKind":"x"}]`), done(6),
			onDisk(2, ""), done(7), opened(3, "a.go", "go", 2, a), done(8), done(9), stop),
		// A didOpen that is cancelled while it waits for a token goes
		// on, and what it then asks or runs gives up.
		configured("{}", token, initialized, opened(1, "a.go", "go", 1, a), note("$/cancelRequest", `{"id":1}`), done(1), edited(2, "a.go", 2, whole(a))),
		configured("{}", token+","+asks, initialized, opened(1, "a.go", "go", 1, a), note("$/cancelRequest", `{"id":1}`), done(1), edited(2, "a.go", 2, whole(a))),
	}
}

// folderSeeds are sessions with an editor that names folders in its
// initialize: gopls tries a view of each on initialized. Folders with
// different URIs come in sessions of their own, because gopls lists
// the folders that failed in the order of a Go map.
func folderSeeds() [][]step {
	const (
		a     = "package a\n"
		token = `"window":{"workDoneProgress":true}`
		asks  = `"workspace":{"configuration":true}`
	)
	done := func(id int) step { return result(id, "null") }
	stop := call("s", "shutdown")
	with := func(members string, steps ...step) []step {
		return append([]step{call("i", "initialize", "{"+members+"}")}, steps...)
	}
	root := `"rootUri":"file://` + place + `"`
	folders := func(list ...string) string { return `"workspaceFolders":[` + strings.Join(list, ",") + `]` }
	here := folder("file://"+place, "here")
	sub := folder("file://"+place+"/sub", "sub")
	web := folder("http://x/y", "web")
	return [][]step{
		with(root+`,"capabilities":{}`, initialized, opened(1, "a.go", "go", 1, a), stop),
		with(folders(here)+`,"capabilities":{}`, call(5, "initialized", "{}"), opened(1, "sub/a.go", "go", 1, a), stop),
		// The same folder twice is tried twice, and failed once.
		with(folders(here, here, folder("file://"+place, "again"))+`,"capabilities":{}`, initialized, stop),
		// A folder that is no file is skipped, and so is one whose
		// directory gopls remembers.
		with(folders(folder("http://x/y", "web"), here, folder("x", "<x> \"y\""))+`,"capabilities":{}`, initialized, stop),
		with(folders(folder("http://x/y", "web"))+`,"capabilities":{}`, initialized, opened(1, "a.go", "go", 1, a)),
		with(folders(here)+`,"capabilities":{}`, onDisk(1, ""), initialized, onDisk(2, "go.mod"), opened(3, "a.go", "go", 1, a)),
		// The folders count before the root, and the root when there
		// are none. A URI is cleaned for nothing but the question
		// whether gopls remembers it.
		with(folders(here)+`,"rootUri":"file:///nonesuch","capabilities":{}`, initialized),
		with(folders()+`,`+root+`,"capabilities":{}`, initialized),
		with(`"workspaceFolders":null,"rootUri":"file://`+place+`/sub/../","capabilities":{}`, onDisk(1, ""), initialized),
		with(`"rootUri":"file://`+place+`/sub/","capabilities":{}`, onDisk(1, "sub"), initialized, opened(2, "sub/a.go", "go", 1, a)),
		with(`"rootUri":"","rootPath":"`+place+`","capabilities":{}`, initialized),
		with(`"rootUri":"file:///","capabilities":{}`, initialized),
		with(folders(folder("file://"+place+"/%61", "a"), folder("file://"+place+"/a", "a"))+`,"capabilities":{}`, initialized),
		// An initialize that is refused names no folders, and the
		// folders are tried once.
		with(root+`,"capabilities":{}`, call(2, "initialize", "{"+folders(folder("file:///other", "o"))+"}"), initialized, call(3, "initialized", "{}")),
		// The settings of each folder are asked for, and the work of
		// each try is told, under a token where the editor makes them.
		with(root+`,"capabilities":{`+asks+`}`, initialized, result(1, `[{"hoverKind":"x"}]`), stop),
		with(folders(here, here)+`,"capabilities":{`+asks+`}`, initialized, refusal(1, 7, "first"), refusal(2, 8, "second"), stop),
		with(folders(here, here)+`,"capabilities":{`+asks+`}`, initialized, refusal(1, 7, "no"), result(2, "[]"), stop),
		with(folders(here, here)+`,"capabilities":{`+asks+`}`, initialized, result(1, "[]"), result(2, "{}"), stop),
		// gopls asks about a folder under the URI as it writes one,
		// and lists the folder as the editor wrote it.
		with(folders(folder("file://"+place+"/s%75b", "sub"))+`,"capabilities":{`+asks+`}`, initialized, refusal(1, 7, "no"), stop),
		with(root+`,"capabilities":{`+token+`}`, initialized, done(1), stop),
		with(root+`,"capabilities":{`+token+`}`, initialized, refusal(1, 7, "no token"), stop),
		with(root+`,"initializationOptions":{"verboseWorkDoneProgress":true},"capabilities":{`+token+`}`, initialized, done(1), done(2), done(3), stop),
		with(root+`,"initializationOptions":{"verboseWorkDoneProgress":true},"capabilities":{}`, initialized, opened(1, "a.go", "go", 1, a), stop),
		with(root+`,"initializationOptions":{"verboseWorkDoneProgress":true},"capabilities":{`+token+`,"workspace":{"configuration":true,"didChangeConfiguration":{"dynamicRegistration":true},"didChangeWatchedFiles":{"dynamicRegistration":true}}}`,
			call(5, "initialized", "{}"), done(1), done(2), result(3, "[]"), done(4), done(5), done(6), stop),
		// A folder that comes is tried as those of initialize are,
		// every time it comes.
		with(root+`,"capabilities":{}`, initialized, moved(1, sub, ""), moved(2, sub+","+web+","+here, ""), moved(3, "", ""),
			call(4, "workspace/didChangeWorkspaceFolders", `{}`), call(5, "workspace/didChangeWorkspaceFolders", `{"event":{"added":null,"removed":null}}`), stop),
		// A folder that goes has no view to lose, which is an error
		// that ends the message before any folder comes. One that is
		// no file is passed over.
		with(root+`,"capabilities":{}`, initialized, moved(1, "", web), moved(2, sub, here), moved(3, sub, web+","+sub+","+here),
			moved(4, "", folder("file://%zz", "bad")), moved(5, "", folder("file:", "short")), moved(6, "", folder("", "none")),
			moved(7, sub, folder("file://%zz", "bad")), moved(8, "", folder("file://"+place+"/sub/../sub", "dots")), stop),
		// Looking for the view of a folder that goes makes gopls
		// forget which folders it remembers. Passing one over does not.
		plain(onDisk(1, "sub"), moved(2, "", here), opened(3, "sub/a.go", "go", 1, a)),
		plain(onDisk(1, "sub"), moved(2, "", web), opened(3, "sub/a.go", "go", 1, a)),
		plain(onDisk(1, "sub"), moved(2, sub, ""), moved(3, "", folder("file://%zz", "bad")), opened(4, "sub/a.go", "go", 1, a)),
		// A message without folders still registers for the files
		// gopls watches, once.
		{moved("a", "", ""), done(1), moved("b", "", "")},
		// Before initialize and before initialized there is no view
		// to add, and after shutdown the folders are still tried.
		{moved(1, here, ""), done(1), call("i", "initialize", `{"capabilities":{}}`), moved(2, here, sub), moved(3, here, ""), initialized, moved(4, here, ""),
			stop, moved(5, sub, ""), moved(6, "", sub), onDisk(7, "sub"), moved(8, sub, "")},
		// The settings of a folder that comes are asked for, and its
		// work is told.
		with(root+`,"initializationOptions":{"verboseWorkDoneProgress":true},"capabilities":{`+token+`,`+asks+`}`, initialized, done(1), done(2), result(3, "[]"), done(4),
			moved(7, sub, ""), done(5), done(6), result(7, `[{"hoverKind":"x"}]`), moved(8, "", sub), note("$/cancelRequest", `{"id":8}`)),
		// Cancelled while it waits for the settings of a folder,
		// initialized gives up that folder and what it asks after it.
		with(root+`,"capabilities":{`+asks+`,"workspace":{"configuration":true,"didChangeConfiguration":{"dynamicRegistration":true}}}`,
			call(5, "initialized", "{}"), note("$/cancelRequest", `{"id":5}`), stop),
	}
}

// files are the names of the files a session built at random opens,
// changes and closes: few, so that a step often meets a file that an
// earlier step left open.
var files = []string{"a.go", "a.go", "a.go", "b.go", "go.mod", "b.txt", "sub", "sub/../a.go", ""}

// texts are what such a session writes into a file.
var texts = []string{
	"package a\n", "package a\n", "package  bb\n\nvar x = 1\n", "", "package", "// c\n\npackage d;import", "\ufeffpackage caf\u00e9\r\n",
	"module x\n", "package a\n#", "one\ntwo\n",
}

// documentStep is one step a session built at random takes with a
// file or with the folders of the editor: of every kind, and with
// ranges that are in the file, past it, or the wrong way round.
func documentStep(rng *rand.Rand, id any) step {
	name := files[rng.Intn(len(files))]
	text := texts[rng.Intn(len(texts))]
	at := func() int { return []int{0, 0, 0, 1, 1, 2, 3, 9}[rng.Intn(8)] }
	change := func() string {
		switch rng.Intn(6) {
		case 0:
			return whole(text)
		case 1:
			return `{"text":"x","rangeLength":1}`
		default:
			line := at()
			return span(line, at(), line+rng.Intn(2), at(), []string{"", "x", "\n", "\u00e9y"}[rng.Intn(4)])
		}
	}
	// Folders that come and go: the directory of the session, one
	// in it under two names, and URIs that are no folder of files.
	someFolders := func() string {
		uris := []string{"file://" + place, in("sub"), in("sub"), in("sub/../sub"), "http://x/y", "file://%zz", ""}
		list := make([]string, rng.Intn(3))
		for i := range list {
			list[i] = folder(uris[rng.Intn(len(uris))], []string{"a", "b c"}[rng.Intn(2)])
		}
		return strings.Join(list, ",")
	}
	switch roll := rng.Intn(22); {
	case roll < 6:
		return opened(id, name, []string{"go", "go", "go.mod", "x"}[rng.Intn(4)], rng.Intn(4), text)
	case roll < 9:
		return edited(id, name, rng.Intn(9), whole(text))
	case roll < 13:
		changes := make([]string, rng.Intn(4))
		for i := range changes {
			changes[i] = change()
		}
		return edited(id, name, rng.Intn(9), changes...)
	case roll < 15:
		if rng.Intn(2) == 0 {
			return saved(id, name)
		}
		return saved(id, name, text)
	case roll < 17:
		return shut(id, name)
	case roll < 20:
		names := make([]string, rng.Intn(4))
		for i := range names {
			names[i] = files[rng.Intn(len(files))]
		}
		return onDisk(id, names...)
	default:
		return moved(id, someFolders(), someFolders())
	}
}
