package modindex

import (
	"fmt"
	"strings"
)

// The builds the records are for: system, architecture, cgo, release,
// build tags, tool tags.
var recContexts = []string{
	"linux amd64 1 27 - -",
	"linux amd64 0 27 - -",
	"windows arm64 1 27 mytag -",
	"darwin arm64 1 20 - goexperiment.jsonv2",
	"js wasm 0 27 linux -",
}

// The names a random change gives a file.
var recNames = []string{
	"a.go", "b.go", "c.go", "z.go", "a_test.go", "b_test.go", "x_linux.go", "x_windows.go",
	"x_linux_amd64.go", "x_arm64.go", "x_linux_test.go", "x_windows_test.go", "c.c", "c_windows.c",
	"h.h", "s.s", "S.S", "x.sx", "s_arm64.s", "o.syso", "o_windows.syso", "w.swig", "w.swigcxx",
	"f.f90", "m.m", "cc.cc", "_a.go", ".a.go", "doc.txt", "A.go", "a.GO", "a.go.txt", "test.go",
	"_test.go", "linux.go", "go",
}

// The pieces a random edit puts into a file.
var recAlphabet = []string{
	"package ", "import ", `"C"`, `"embed"`, `"fmt"`, `"os"`, "//go:build ", "// +build ", "linux",
	"windows", "ignore", "!", " && ", " || ", "\n", "\n\n", "/*", "*/", "//", "#cgo ", "CFLAGS: ",
	"LDFLAGS: ", "pkg-config: ", "${SRCDIR}", `"`, "`", "'", "(", ")", "_test", "documentation",
	"\x00", "\xef\xbb\xbf", "//go:embed ", "//line ", ":10", ":3:4", "x.go", "/abs/y.go",
	"//go:binary-only-package\n", "\r", ";", "p", "q", ".", "_", " ", "\t", `\`, "\xff", "var x int\n",
	"func f() {}\n", "cgo", "go1.21", "amd64", "nocallback f", "-I. ", "-DX=1 ", "é",
	" // import \"x/y\"\n", " /* import \"x/y\" */", "// import ", "\"x/z\"",
}

func recf(name, data string) recFile {
	return recFile{name: name, data: data}
}

// The directories the records start from.
var recDirs = [][]recFile{
	// Import comments, which go/build reads when asked: one path, two
	// paths, no path, an empty one, and files that are not asked.
	{recf("a.go", "package p // import \"x/y\"\n"), recf("b.go", "package p /* import \"x/y\" */\n")},
	{
		recf("a.go", "package p // import \"x/y\"\n"), recf("b.go", "package p // import `x/z`\n"),
		recf("c.go", "package p // import \"x/w\"\n"),
	},
	{recf("a.go", "package p // import x/y\n"), recf("b.go", "package p // import \"x/y\"\n")},
	{recf("a.go", "package p // import \"\"\n"), recf("b.go", "package p // import \"x/y\"\n"), recf("c.go", "package p // import 'z'\n")},
	{
		recf("a.go", "package p\n"), recf("a_test.go", "package p // import \"x/t\"\n"),
		recf("x_test.go", "package p_test // import \"x/u\"\n"),
		recf("d.go", "package documentation // import \"x/d\"\n"),
		recf("i.go", "//go:build ignore\n\npackage p // import \"x/i\"\n"),
		recf("x_windows.go", "package p // import \"x/w\"\n"),
	},
	{recf("a.go", "package p // import \"x/y\"\n\nimport (\n"), recf("b.go", "package q // import \"x/z\"\n")},
	{recf("a.go", "// Doc.\n\n/* More. */ package p // /* a */ import \"x\\xffy\"\n"), recf("b.go", "package p // import \"x\"\n")},
	// An empty path after a path, and a comment that is no path in a
	// test that uses cgo: the first thing wrong with a file is its error.
	{recf("a.go", "package p // import \"x\"\n"), recf("b.go", "package p // import \"\"\n")},
	{recf("a.go", "package p\n"), recf("a_test.go", "package p // import x\n\nimport \"C\"\n")},
	// A carriage return before the package clause, which is space.
	{recf("a.go", "// Doc.\r\n\r\npackage p /* import \"x/y\" */\r\n")},
	// Nothing, and nothing for Go.
	{},
	{recf("doc.txt", "text\n"), recf("_a.go", "package a\n"), recf(".a.go", "package a\n")},
	{recf("c.c", "int x;\n"), recf("h.h", "// h\n")},
	// A plain package with tests of both kinds.
	{
		recf("a.go", "// Package p is a package.\npackage p\n\nimport \"fmt\"\n\nvar _ = fmt.Sprint\n"),
		recf("b.go", "package p\n\nimport (\n\t\"os\"\n\tf \"fmt\"\n\t_ \"embed\"\n\t. \"strings\"\n)\n"),
		recf("a_test.go", "package p\n\nimport \"testing\"\n"),
		recf("x_test.go", "package p_test\n\nimport (\n\t\"testing\"\n\t\"fmt\"\n)\n"),
	},
	// Only tests.
	{recf("a_test.go", "package p\nimport \"testing\"\n")},
	{recf("a_test.go", "package p_test\nimport \"testing\"\n")},
	{recf("a_test.go", "package p_test\n"), recf("b_test.go", "package p\n")},
	{recf("a_test.go", "package p\n"), recf("b_test.go", "package p_test\n"), recf("c_test.go", "package q_test\n")},
	// A file that is no test in a package named like one.
	{recf("a.go", "package p_test\n"), recf("a_test.go", "package p_test\n"), recf("b_test.go", "package p_test_test\n")},
	{recf("a.go", "package p\n"), recf("z_test.go", "package p_test_test\n")},
	// Two packages, and three.
	{recf("a.go", "package a\n"), recf("b.go", "package b\n")},
	{recf("a.go", "package a\n"), recf("b.go", "package b\n"), recf("c.go", "package c\nimport \"os\"\n")},
	{recf("a.go", "package main\n"), recf("b_test.go", "package other\n")},
	// The package named documentation, and files for other builds.
	{recf("a.go", "package p\n"), recf("doc.go", "//go:binary-only-package\n\npackage documentation\n")},
	{recf("doc.go", "package documentation\n")},
	{recf("a.go", "package p\n"), recf("b.go", "//go:build ignore\n\npackage main\n\nimport \"os\"\n")},
	{recf("a.go", "package p\n"), recf("b.go", "// +build ignore\n\npackage main\n")},
	{recf("a.go", "//go:build windows || mytag\n\npackage p\n"), recf("b.go", "//go:build !windows\n\npackage q\n")},
	{recf("x_linux.go", "package p\nimport \"os\"\n"), recf("x_windows.go", "package q\nimport \"fmt\"\n"), recf("x_js_wasm.go", "package r\n")},
	{recf("a.go", "// +build linux\n// +build amd64\n\npackage p\n"), recf("b.go", "// +build !linux\n\npackage p\n")},
	{recf("a.go", "//go:build go1.21\n\npackage p\n"), recf("b.go", "//go:build !go1.21\n\npackage p\n"), recf("c.go", "//go:build goexperiment.jsonv2\n\npackage p\n")},
	// Constraint lines that are wrong.
	{recf("a.go", "package p\n"), recf("b.go", "//go:build linux &&\n\npackage p\n")},
	{recf("a.go", "package p\n"), recf("b.go", "//go:build linux\n//go:build amd64\n\npackage p\n")},
	{recf("a.go", "package p\n"), recf("b_windows.go", "//go:build (\n\npackage p\n")},
	{recf("a.go", "package p\n"), recf("b_windows.go", "//go:build a\n//go:build b\npackage p\n")},
	{recf("a.go", "//go:build )\n\npackage q q\n"), recf("b.go", "package p\n")},
	{recf("a.go", "package p\n"), recf("c.c", "//go:build linux &&\n"), recf("h.h", "//go:build a\n//go:build b\n"), recf("z.go", "package p\n")},
	{recf("a.go", "package p\n"), recf("b.go", "// +build (\n\npackage p\n")},
	// Files that do not parse.
	{recf("a.go", "package p\n"), recf("b.go", "package p\n\nimport\n")},
	{recf("a.go", "package\n")},
	{recf("a.go", "pakage p\n")},
	{recf("a.go", "")},
	{recf("a.go", "package p\nimport \"a b\"\n")},
	{recf("a.go", "package p\nimport \"fmt\"\nimport \"\"\nimport \"os\"\n")},
	{recf("a.go", "package p\nimport `a\\b`\n")},
	{recf("a.go", "package p\nimport 'a'\nimport 1\nimport \"x\n")},
	{recf("a.go", "package p\n"), recf("b.go", "package p\nimport ( \"fmt\"; \"os\" \"io\" )\n")},
	{recf("a.go", "package p\n"), recf("b_windows.go", "package q\nimport \"a b\"\n"), recf("c_windows.go", "package 1\n")},
	{recf("a.go", "package p\n"), recf("b.go", "//go:build ignore\n\npackage 1 2\n")},
	{recf("a_test.go", "package p;\nimport )\n"), recf("b.go", "package q\n")},
	{recf("a.go", "package p\n\nimport (\n\t\"fmt\"\n\t\"os\n)\n\nfunc f() {\n")},
	// NUL bytes and files that end early.
	{recf("a.go", "package p\n"), recf("b.go", "\x00package p\n")},
	{recf("a.go", "package p\n"), recf("b.go", "package p\nimport \"fmt\"\n\nvar x = \"\x00\"\n")},
	{recf("a.go", "package p\n"), recf("b_windows.go", "pack\x00age p\n")},
	{recf("a.go", "package p\n"), recf("c.c", "/* \x00 */\n"), recf("h.h", "/* open\n"), recf("s.s", "/ x\n"), recf("S.S", "\x00"), recf("w.swig", "// ok\n\x00")},
	{recf("a.go", "package p\nimport \"C\"\n"), recf("c.c", "/* \x00 */\n"), recf("S.S", "\x00")},
	{recf("a.go", "package p /* open\n")},
	// A byte order mark, carriage returns, and no newline at the end.
	{recf("a.go", "\xef\xbb\xbfpackage p\r\n\r\nimport \"fmt\"\r\n"), recf("b.go", "\xef\xbb\xbf\xef\xbb\xbfpackage p\n")},
	{recf("a.go", "//go:build linux\r\n\r\npackage p\r\nimport \"os\""), recf("b.go", "package p")},
	// Sources that are not Go.
	{
		recf("a.go", "package p\n"), recf("c.c", "int x;\n"), recf("cc.cc", ""), recf("cpp.cpp", ""),
		recf("cxx.cxx", ""), recf("m.m", ""), recf("h.h", ""), recf("hh.hh", ""), recf("hpp.hpp", ""),
		recf("hxx.hxx", ""), recf("f.f", ""), recf("F.F", ""), recf("for.for", ""), recf("f90.f90", ""),
		recf("s.s", ""), recf("S.S", ""), recf("sx.sx", ""), recf("w.swig", ""), recf("w.swigcxx", ""),
		recf("o.syso", "\x00\x01"), recf("o_windows.syso", ""), recf("c_windows.c", ""),
		recf("s_arm64.s", "//go:build ignore\n"), recf("y.s", "// +build ignore\n\nTEXT\n"),
		recf("z.S", "//go:build ignore\n"), recf("t.txt", ""), recf("Makefile", ""), recf("x.C", ""),
	},
	{
		recf("a.go", "package p\n\n// #cgo CFLAGS: -I.\nimport \"C\"\n"), recf("c.c", "int x;\n"),
		recf("s.s", ""), recf("S.S", ""), recf("sx.sx", ""), recf("a.S", ""), recf("z.S", "//go:build ignore\n"),
		recf("o.syso", ""),
	},
	// Cgo.
	{recf("a.go", "package p\n\n/*\n#cgo CFLAGS: -DX=1 -I${SRCDIR}/inc\n#cgo linux LDFLAGS: -lm\n#cgo windows,!arm64 darwin pkg-config: gtk\n#include <stdio.h>\n*/\nimport \"C\"\n\nimport \"unsafe\"\n")},
	{recf("a.go", "package p\nimport \"C\"\n"), recf("b.go", "package p\nimport \"fmt\"\n")},
	{recf("a.go", "package p\n\n// #cgo CFLAGS -DX\nimport \"C\"\n")},
	{recf("a.go", "package p\n\n//  #cgo : -DX\nimport \"C\"\n")},
	{recf("a.go", "package p\n\n// #cgo NOFLAGS: -DX\nimport \"C\"\n")},
	{recf("a.go", "package p\n\n/*\n\t#cgo CFLAGS: \"-DX\n*/\nimport \"C\"\n")},
	{recf("a.go", "package p\n\n// #cgo CFLAGS: -DX\\\nimport \"C\"\n")},
	{recf("a.go", "package p\n\n// #cgo CFLAGS: -D'X Y' \"a b\" -DZ=\\\" ''\nimport \"C\"\n")},
	{recf("a.go", "package p\n\n// #cgo CFLAGS: -DX;rm\nimport \"C\"\n")},
	{recf("a.go", "package p\n\n// #cgo LDFLAGS: ${SRCDIR}\n// #cgo CFLAGS: ${SRCDIR}${SRCDIR}x é\nimport \"C\"\n")},
	{recf("a.go", "package p\n\n// #cgo LDFLAGS: a${SRCDIR}&\nimport \"C\"\n")},
	{recf("a.go", "package p\n\n// #cgo windows NOFLAGS: -DX\n// #cgo (linux && amd64) || js BADVERB: x\nimport \"C\"\n")},
	{recf("a.go", "package p\n\n// #cgo linux&& CFLAGS: ;\n// #cgo !linux,!windows !darwin CFLAGS: ;\nimport \"C\"\n")},
	{recf("a.go", "package p\n\n// #cgo nocallback f\n// #cgo noescape f\n// #cgo noescape f g\n// #cgo\tCFLAGS:\t-DX\n// #cgoCFLAGS: ;\n//#cgo CFLAGS: -DY\nimport \"C\"\n")},
	{recf("a.go", "package p\n\nimport (\n\t\"fmt\"\n\t// #cgo BAD: x\n\t\"C\"\n)\n")},
	{recf("a.go", "package p\n\n// #cgo BAD: x\nimport (\n\t\"C\"\n)\n")},
	{recf("a.go", "package p\n\n// #cgo BAD: x\nimport (\n\t\"C\"\n\t\"fmt\"\n)\n")},
	{recf("a.go", "package p\n\n// #cgo CFLAGS: -DX\nimport \"C\"\n\n// #cgo BAD: y\nimport \"C\"\n")},
	{recf("a.go", "package p\n\n// #cgo BAD: x\n\nimport \"C\"\n")},
	{recf("a.go", "package p\n"), recf("a_test.go", "package p\n\n// #cgo BAD: x\nimport \"C\"\n")},
	{recf("a_test.go", "package p_test\nimport \"C\"\nimport \"C\"\n"), recf("b.go", "package q\n")},
	{recf("a.go", "package p\nimport \"C\"\n"), recf("b.go", "package q\n// #cgo BAD: x\nimport \"C\"\n")},
	// Embedding.
	{
		recf("a.go", "package p\n\nimport _ \"embed\"\n\n//go:embed a.txt b/*.txt\nvar x string\n\n//go:embed \"c d\" `e\\f` \"g\\x41\"\n//go:embed a.txt\nvar y string\n"),
		recf("a_test.go", "package p\nimport \"embed\"\n//go:embed t.txt\nvar t embed.FS\n"),
		recf("x_test.go", "package p_test\nimport \"embed\"\n//go:embed x.txt\nvar t embed.FS\n"),
	},
	{recf("a.go", "package p\n\n//go:embed early.txt\nimport _ \"embed\"\n\nfunc f() {\n\t//go:embed in.txt\n}\n/* //go:embed no.txt */\n//go:embed\n//go:embedded x\n//go:embed\ta b\r\n// //go:embed c\n//go:embed \"open\n//go:embed \"a\"b\n//go:embed z")},
	{recf("a.go", "package p\n\n//go:embed a.txt\nvar x string\n")},
	{recf("a.go", "package p\nimport \"embed\"\n//line y.go:10\n//go:embed a\n/*line :3:4*/ //go:embed b\n//line /abs/z.go:7:2\n//go:embed c\n")},
	{recf("a.go", "package p\nimport \"C\"\nimport _ \"embed\"\n//go:embed a\nvar x string\n")},
	// Line directives before the imports.
	{recf("a.go", "//line p.y:5\npackage p\n\nimport \"fmt\"\n/*line q.y:9:3*/ import \"os\"\n//line :20\nimport \"io\"\n/*line :30:1*/ import \"net\"\n//line ../r.y:1\nimport \"log\"\n//line /abs/s.y:2\nimport \"errors\"\n")},
	{recf("a.go", "//line p.y:5\npackage p\n\nimport )\n"), recf("b.go", "//line /q.y:7:9\npackage p; import \"a b\"\n")},
	// The same import in several files, and its first place.
	{recf("b.go", "package p\nimport \"os\"\nimport \"fmt\"\n"), recf("a.go", "package p\n\n\nimport ( \"io\"; \"fmt\" )\nimport \"fmt\"\n")},
	// The marker for a package without source.
	{recf("a.go", "//go:binary-only-package\n\npackage p\n")},
	{recf("a.go", "package p\n"), recf("a_test.go", "//go:binary-only-package\n\npackage p\n"), recf("c.c", "//go:binary-only-package\n")},
	{recf("a.go", "/*\n//go:binary-only-package\n*/\npackage p\n"), recf("b.go", " //go:binary-only-package \npackage p\n")},
	{recf("a_windows.go", "//go:binary-only-package\n\npackage p\n"), recf("b.go", "//go:build ignore\n//go:binary-only-package\n\npackage p\n"), recf("c.go", "package p\n")},
	// A file that cannot be opened.
	{recf("a.go", "package p\n"), {name: "b.go", dangling: true}},
	{recf("a.go", "package p\n"), {name: "b_windows.go", dangling: true}, {name: "c.c", dangling: true}, {name: "o.syso", dangling: true}},
	// Errors of the parser, which Go sorts by file, line, column and
	// message. A //line directive without a column leaves none.
	{recf("b.go", "//line /q.//7:9\npage p\n")},
	{recf("a.go", "port p\n//line /abs/y.go:7:2\n/* open")},
	{recf("a.go", "pa\nq")},
	{recf("a.go", "p/*ace\n")},
	{recf("a.go", "//line x.y:5\npackage p; import \"\\q\\xZZ\"\n")},
	{recf("a.go", "package p\n//line ./a.y:5\nimport \"\\q\"\n//line a.y:5\nimport \"\\xZZ\"\n")},
	{recf("a.go", "/*line q.y:9:3*/\xef\xbb\xbfpackage p\n")},
	{recf("a.go", ":10/*line q.y:9:3*/\xef\xbb\xbfpackage p\n")},
	// A NUL byte in a comment, and a comment that does not end.
	{recf("a.go", "/* \x00 */\npackage p\n")},
	{recf("a.go", "/*/ open")},
	// A Go file that does not parse and has a wrong //go:build line.
	{recf("a.go", "//go:build package p")},
	{recf("S.S", "x\n"), recf("b.go", "//go:build linux &&\n\npackage p\n")},
	// An import and an embed pattern with the same text.
	{recf("a.go", "package p\nimport \"embed\"\n//go:embed embed\nvar x embed.FS\n")},
	// Many imports in two files, in two orders.
	{recf("a.go", recManyImports(false)), recf("b.go", recManyImports(true))},
	// Embed lines with a carriage return, and of another tool.
	{recf("a.go", "package p\nimport _ \"embed\"\n//go:embed a\rb\nvar x string\n")},
	{recf("a.go", "package p\nimport _ \"embed\"\n//go:emb\red a\n//go:\rembed b\nvar x string\n")},
	{recf("a.go", "package p\nimport _ \"embed\"\n//tool:embed a\nvar x string\n")},
	// Import paths that are none.
	{recf("a.go", "package p\nimport `a\tb`\n")},
	{recf("a.go", "package p\nimport \"a\xffb\"\n")},
	// What makes a comment line a #cgo line, and whose comment counts.
	{recf("a.go", "package p\n\n// #cgo\tBAD: x\nimport \"C\"\n")},
	{recf("a.go", "package p\n\n// #cgoBAD: x\nimport \"C\"\n")},
	{recf("a.go", "package p\n\n// #cgo BAD: x\nimport (\n\t// #cgo CFLAGS: -DX\n\t\"C\"\n)\n")},
	// The arguments of a #cgo line.
	{recf("a.go", "package p\n\n// #cgo LDFLAGS: a\t&\nimport \"C\"\n")},
	{recf("a.go", "package p\n\n// #cgo CFLAGS: \"\" -x\nimport \"C\"\n")},
	{recf("a.go", "package p\n\n// #cgo CFLAGS: -D ''\nimport \"C\"\n")},
	{recf("a.go", "package p\n\n// #cgo nocallback\nimport \"C\"\n")},
	{recf("a.go", "package p\n\n// #cgo CFLAGS: -DX:1 ;\nimport \"C\"\n")},
	// Conditions of a #cgo line that are a //go:build expression by one
	// character, and no expression.
	{recf("a.go", "package p\n\n// #cgo !(x BAD: a\nimport \"C\"\n")},
	{recf("a.go", "package p\n\n// #cgo !x) BAD: a\nimport \"C\"\n")},
	{recf("a.go", "package p\n\n// #cgo !a&b BAD: a\nimport \"C\"\n")},
	{recf("a.go", "package p\n\n// #cgo !a|b BAD: a\nimport \"C\"\n")},
}

// recManyImports is a file with more imports than a sort takes in one
// pass, in one order or the other.
func recManyImports(reverse bool) string {
	var b strings.Builder
	b.WriteString("package p\n")
	for i := range 40 {
		if reverse {
			i = 39 - i
		}
		fmt.Fprintf(&b, "import \"p%02d\"\n", i*7%40)
	}
	return b.String()
}

// Seeds with one character each: the characters no import path may have,
// the characters an argument of a #cgo line may have, and its verbs.
func init() {
	for _, ch := range "!\"#$%&'()*,:;<=>?[\\]^{|}`\xef\xbf\xbd" {
		quote := "\""
		if ch == '"' || ch == '\\' {
			quote = "`"
		}
		recDirs = append(recDirs, []recFile{recf("a.go", "package p\nimport "+quote+"a"+string(ch)+"b"+quote+"\n")})
	}
	for _, ch := range "+-.,/=_:$@%! ~^" {
		recDirs = append(recDirs, []recFile{recf("a.go", "package p\n\n// #cgo CFLAGS: \"a"+string(ch)+"b\"\nimport \"C\"\n")})
	}
	for _, verb := range []string{"CFLAGS", "CPPFLAGS", "CXXFLAGS", "FFLAGS", "LDFLAGS", "pkg-config"} {
		recDirs = append(recDirs, []recFile{recf("a.go", "package p\n\n// #cgo "+verb+": -x\nimport \"C\"\n")})
	}
}

// A directory with a name that is not safe on a command line. cgo
// refuses it where a #cgo line names it with ${SRCDIR}.
const recUnsafeDir = "/tmp/rgopls-gobuild/d (x)"

// The directories recorded in recUnsafeDir.
var recUnsafeDirs = [][]recFile{
	{recf("a.go", "package p\n\n// #cgo CFLAGS: -I${SRCDIR}/inc\nimport \"C\"\n")},
	{recf("a.go", "package p\n\n// #cgo CFLAGS: -Iinc\nimport \"C\"\n")},
	{recf("a.go", "package p\n\n// #cgo CFLAGS: ${SRCDIR}\nimport \"C\"\n")},
	{recf("a.go", "pa\n"), recf("a_test.go", "package p\nimport \"C\"\n")},
}
