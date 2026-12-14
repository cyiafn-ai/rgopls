package main

import "strings"

// defsPackages is a text for the file e.go of the folder defs with the
// names gopls shows as packages: a package clause with a doc comment in
// a file whose build constraint asks for an older Go, imports of the
// library under its own name, another name, `_` and `.`, of `unsafe`,
// which has no doc comment, and of a package the go command does not
// list, and uses of those names.
const defsPackages = "//go:build go1.22\n\n" +
	"// Package def is documented here.\n" +
	"//\n" +
	"// It has a second paragraph.\n" +
	"package def\n\n" +
	"import (\n" +
	"\t\"unsafe\"\n\n" +
	"\t\"example.com/defs/in\"\n" +
	"\tlib \"example.com/defs/lib\"\n" +
	"\t_ \"example.com/defs/lib\"\n" +
	"\t. \"example.com/defs/lib\"\n" +
	")\n\n" +
	"var used = lib.Count + int(unsafe.Sizeof(0)) + in.V + Other\n"

// defsUndocumented is e.go without a doc comment on its package
// clause, so that no file of the package has one.
const defsUndocumented = "package def\n\n" +
	"import other \"example.com/defs/lib\"\n\n" +
	"var used = other.Count\n"

// packageAsks are the places of defsPackages that gopls shows a
// package at.
var packageAsks = []hoverAsk{
	{"package def", 8}, {"package def", 10}, {"\"unsafe\"", 1}, {"\"unsafe\"", 0}, {"\"example.com/defs/in\"", 3},
	{"lib \"example", 0}, {"lib \"example", 6}, {"_ \"example", 0}, {". \"example", 0}, {". \"example", 4},
	{"lib.Count", 1}, {"unsafe.Sizeof", 2}, {"in.V", 0},
}

// hoveredPackageSeeds are sessions in which an editor asks for the
// hover of package clauses, imports and package names, in the formats
// and details that show their parts.
func hoveredPackageSeeds() [][]step {
	stop := call("s", "shutdown")
	never := `"diagnosticsDelay":"1h"`
	const e, d = "defs/e.go", "defs/d.go"
	with := func(formats, options string) []step {
		steps := []step{opened(1, e, "go", 1, defsPackages)}
		for i, ask := range packageAsks {
			steps = append(steps, hoverAt(2+i, e, placeOf(defsPackages, ask.needle, ask.off)))
		}
		steps = append(steps, hoverAt(2+len(packageAsks), d, placeOf(defsD, "package def", 8)))
		return hoverWith(formats, never+options, append(steps, stop)...)
	}
	bare := []step{
		opened(1, e, "go", 1, defsUndocumented),
		hoverAt(2, e, placeOf(defsUndocumented, "package def", 9)),
		hoverAt(3, e, placeOf(defsUndocumented, "other \"", 2)),
		hoverAt(4, e, placeOf(defsUndocumented, "other.Count", 3)),
		hoverAt(5, d, placeOf(defsD, "package def", 8)),
		hoverAt(6, "defs/lib/l.go", placeOf(defsLib, "package lib", 8)),
		stop,
	}
	// GOPRIVATE naming the library drops the link of its name, and a
	// version of its module, replaced by another, goes into the link.
	named := func(list string) []step {
		session := hoverWith("", never, opened(1, e, "go", 1, defsUndocumented), hoverAt(2, e, placeOf(defsUndocumented, "other.Count", 3)), stop)
		session[0] = tool(typedLists(list))
		return session
	}
	private := named(defsAll)
	privately := typedLists(defsAll)
	privately.env = reply{out: strings.Replace(goodEnv.out, `"GOPRIVATE":""`, `"GOPRIVATE":"example.com/defs/lib,x"`, 1)}
	private[0] = tool(privately)
	module := `"Module":{"Path":"example.com/defs/lib","Version":"v1.2.3","Replace":{"Path":"example.com/fork","Version":"v0.9.0"}`
	versioned := named(defsRoot + strings.Replace(defsLibPkg, `"Module":{"Path":"example.com/defs","Main":true`, module, 1) + defsOthers)
	return [][]step{
		with("", ""),
		with("", `,"hoverKind":"SingleLine"`),
		with("", `,"hoverKind":"Structured"`),
		with("", `,"hoverKind":"SynopsisDocumentation"`),
		with(`["plaintext"]`, `,"hoverKind":"FullDocumentation"`),
		hoverWith("", never, bare...),
		private,
		versioned,
	}
}
