// The directories and builds that show how the module loader reads the
// imports of a directory: where its two readers differ from each other,
// and from go/build.
package modindex

// Builds whose tags the module loader judges in its own way. A tag of
// -tags that names a system brings the family of that system with it,
// and boringcrypto is no other name for the experiment.
var recLoaderContexts = []string{
	"linux amd64 1 27 - -",
	"linux amd64 0 27 - -",
	"linux amd64 1 27 android -",
	"linux amd64 1 27 ios,illumos -",
	"android arm64 1 27 - -",
	"ios arm64 0 27 - -",
	"illumos amd64 0 27 - -",
	"linux amd64 0 27 boringcrypto goexperiment.boringcrypto",
	"linux amd64 0 27 - goexperiment.boringcrypto",
	"plan9 amd64 0 26 cgo,unix -",
	"windows amd64 0 27 gc,arm64 -",
}

// recTagged is a file that imports the path "on/" + tag when tag holds.
func recTagged(name, tag string) recFile {
	return recf(name, "//go:build "+tag+"\n\npackage p\n\nimport \"on/"+tag+"\"\n")
}

// recNamed is a file that imports its own name.
func recNamed(name string) recFile {
	return recf(name, "package p\n\nimport \"named/"+name+"\"\n")
}

// The directories the records about the module loader start from.
var recScanDirs = [][]recFile{
	// One file for each tag, and one for each name that stands for one.
	{
		recTagged("a.go", "linux"), recTagged("b.go", "darwin"), recTagged("c.go", "solaris"),
		recTagged("d.go", "unix"), recTagged("e.go", "boringcrypto"), recTagged("f.go", "android"),
		recTagged("g.go", "cgo"), recTagged("h.go", "go1.27"), recTagged("i.go", "go1.28"),
		recTagged("j.go", "gc"), recTagged("k.go", "amd64"), recTagged("l.go", "!linux"),
		recTagged("m.go", "ios"), recTagged("n.go", "illumos"), recTagged("o.go", "windows"),
		recTagged("p.go", "goexperiment.boringcrypto"), recTagged("q.go", "arm64"),
		recTagged("r.go", "go1.1"), recTagged("s.go", "go1.01"), recTagged("t.go", "plan9"),
		recf("always.go", "package p\n"),
	},
	{
		recNamed("x_linux.go"), recNamed("x_darwin.go"), recNamed("x_solaris.go"), recNamed("x_android.go"),
		recNamed("x_ios.go"), recNamed("x_illumos.go"), recNamed("x_linux_arm64.go"), recNamed("x_amd64.go"),
		recNamed("x_ios_test.go"), recNamed("x_linux_amd64_test.go"), recNamed("x_windows_arm64.go"),
		recNamed("x_arm64.go"), recNamed("x_plan9.go"), recNamed("linux.go"), recNamed("x_unix.go"),
		recNamed("x_cgo.go"), recNamed("x_gc.go"), recf("always.go", "package p\n"),
	},
	{recf("a.go", "// +build linux\n// +build amd64\n\npackage p\nimport \"both\"\n"), recf("b.go", "// +build darwin solaris,amd64\n\npackage p\nimport \"either\"\n"), recf("c.go", "package p\n")},
	{recf("a.go", "// +build linux\n// +build no good\n// +build !no-good\n\npackage p\nimport \"a\"\n"), recf("c.go", "package p\n")},
	// Imports the reader takes and the parser does not, and the other way.
	{recf("a.go", "package p\nimport (\"a\" \"b\")\n"), recf("b.go", "package p\nimport \"z\"\n")},
	{recf("a.go", "package p\nimport \"a b\"\nimport \"ok\"\n")},
	{recf("a.go", "package p\nimport \"\\q\"\nimport \"ok\"\n")},
	{recf("a.go", "package p\nimport \"a\"; import \"b\"; var x = \"c\"\n")},
	{recf("a.go", "package p\nimport . \"dot\"\nimport _ \"blank\"\nimport name \"named\"\nimport (\n\t\"in\"\n\tq `raw`\n)\n")},
	{recf("a.go", "package p\nimport x.y \"weird\"\nimport \"after\"\n")},
	{recf("a.go", "package p\nimport \"a\"\nimport x\nimport \"after\"\n")},
	{recf("a.go", "package p\nimport \"a\"\nimport \"unfinished\n")},
	{recf("a.go", "package p\nimport `a\xffb`\n"), recf("b.go", "package p\nimport \"a\xffb\"\n")},
	{recf("a.go", "package p\nimport `a\xffb`\nimport `a\xfeb`\nimport \"a\xffb\"\n")},
	{recf("a.go", "package p\nimport `a\rb`\nimport \"a\\x62\"\nimport \"\\u00e9\"\n")},
	{recf("a.go", "package p\nimport \"\"\nimport ``\nimport \"b\"\n")},
	{recf("a.go", "package 1x\nimport \"a\"\n")},
	// The parser ends the imports at a lone semicolon. The reader goes on.
	{recf("a.go", "package p;;import \"after/two\"\n")},
	{recf("a.go", "package p\nimport \"before\"\n;import \"after/lone\"\n")},
	{recf("a.go", "package p\nimport \"same\"\n;import `same`\n")},
	{recf("a.go", "package p\n/ 2\nimport \"never\"\n")},
	{recf("a.go", "\xef\xbb\xbfpackage p\nimport \"marked\"\n")},
	// The pseudo-package C, in every spelling, with and without cgo.
	{recf("a.go", "package p\nimport \"C\"\nimport \"with/c\"\n"), recf("b.go", "package p\nimport \"plain\"\n")},
	{recf("a.go", "package p\nimport `C`\nimport \"with/raw/c\"\n"), recf("b.go", "package p\nimport \"plain\"\n")},
	{recf("a.go", "package p\nimport \"\\x43\"\nimport \"with/escaped/c\"\n"), recf("b.go", "package p\nimport \"plain\"\n")},
	{recf("a.go", "package p\nimport \"C\"\n")},
	{recf("a.go", "package p\nimport (\"C\" \"with/c\")\n"), recf("b.go", "package p\n")},
	{recf("a_test.go", "package p\nimport \"C\"\nimport \"with/c\"\n"), recf("b_test.go", "package p\nimport \"plain\"\n")},
	// A NUL byte: before the reader stops, where it stops, and after.
	{recf("a.go", "package p\nimport \"a\"\x00\n"), recf("b.go", "package p\nimport \"b\"\n")},
	{recf("a.go", "packag p\n\x00"), recf("b.go", "package p\nimport \"b\"\n")},
	{recf("a.go", "package p\nimport \"a\"\nimport x\nvar s = \"\x00\"\n")},
	{recf("a.go", "package p; / \x00\n")},
	{recf("a.go", "package p; /  \x00\n")},
	{recf("a.go", "package p\n\nvar s = \"\x00\"\n")},
	{recf("b.go", "package p\x00\n"), recf("a_test.go", "packag p\n\x00")},
	{recf("a.go", "package p\n"), recf("x_windows.go", "package p\x00\n"), recf("y.go", "//go:build ignore\n\npackage p\x00\n")},
	{recf("y.go", "//go:build ignore\n\npackag\n\x00\n")},
	// Constraint lines that are wrong, and two of them.
	{recf("a.go", "//go:build linux\n//go:build amd64\n\npackage p\nimport \"twice\"\n"), recf("b.go", "package p\nimport \"b\"\n")},
	{recf("a.go", "//go:build linux\n//go:build amd64\n\npackage p\nimport \"twice\"\n")},
	{recf("a.go", "//go:build linux &&\n\npackage p\nimport \"wrong\"\n"), recf("b.go", "package p\nimport \"b\"\n")},
	{recf("a.go", "//go:build linux &&\n\npackage p\nimport \"wrong\"\n")},
	{recf("a.go", "//go:build linux\n//go:build amd64\n\npackage p\nimport \"C\"\n")},
	{recf("a.go", "//go:build linux\n//go:build amd64\n\npackag p\n\x00")},
	{recf("a.go", "//go:build linux\n//go:build amd64\n\npackage p\x00\n")},
	// A link to nothing, alone and beside a file.
	{{name: "a.go", dangling: true}},
	{{name: "a.go", dangling: true}, recf("b.go", "package p\nimport \"b\"\n")},
	{{name: "a_test.go", dangling: true}, {name: "x_windows.go", dangling: true}},
	{{name: "c.c", dangling: true}, recf("b.go", "package p\nimport \"b\"\n")},
	// Tests, files that are no Go, and the order of the answer.
	{recf("a.go", "package p\nimport \"b\"\nimport \"a\"\nimport \"B\"\nimport \"a/b\"\nimport \"a-b\"\nimport \"a\"\n"), recf("b.go", "package q\nimport \"a\"\nimport \"0\"\n")},
	{recf("a_test.go", "package p\nimport \"t\"\n"), recf("b_test.go", "package p_test\nimport \"x\"\nimport \"t\"\n"), recf("a.go", "package p\nimport \"t\"\n")},
	{recf("_test.go", "package p\nimport \"hidden\"\n"), recf("test.go", "package p\nimport \"test\"\n"), recf("x_test.go.go", "package p\nimport \"double\"\n")},
	{recf("c.c", "import \"c\"\n"), recf("a.GO", "package p\nimport \"upper\"\n"), recf("a.go.txt", "package p\nimport \"txt\"\n")},
	{recf("x_windows.go", "package p\nimport \"w\"\n")},
	{recf("a.go", "//go:build ignore\n\npackage p\nimport \"ignored\"\n")},
	{recf("a.go", "")},
	{recf("a.go", "import \"no/package\"\n")},
}
