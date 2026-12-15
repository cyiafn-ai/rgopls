package main

import "strings"

// The files of the folder refs as an editor has them for renamings
// across packages: with doc links to the names of the library, from
// the library itself, through an import with a name of its own beside
// a blank one, through an import with a dot and from the package
// between, which has a package-level name, a local and a field of
// the new name of the library's names.
var (
	renameLib = strings.Replace(refsLib, "// New makes one.",
		"// New makes one, as [Named] says; see [*Named.Age], [Count][Limit], [Wrapped] and [lib.Count].\n// [New]: is a definition, [Count.x.y] and [*Pair] are links.", 1)
	renameS = strings.Replace(refsS, "var inS =",
		"// inS reads [two.Count], [lib.Count], [*two.Named.Name], [Middle], [mid.Middle] and [two.Limit]:\n// [two.New]\nvar inS =", 1)
	renameMid = strings.Replace(refsMid, "// Count is not the library's.",
		"// Count is not the library's [lib.Count] nor [lib.Named.Name], [Middle] or [mid.Middle].", 1) + `
// Renamed has the name that the library's names are given.
var Renamed = 0

func shadowed(b struct{ Renamed int }) int {
	Renamed := b.Renamed
	return Renamed + lib.Count
}

func selected(b struct{ Renamed int }) int {
	n := 1
	return n + b.Renamed
}
`
)

// renamedGlobalSeeds are sessions in which an editor renames names
// that other packages name: at every token of the library, open with
// doc links, to a new exported name with and without the tests of the
// library listed, and with them to an unexported name and to a name
// the library has; and at every token of the other files of the
// folder refs that use the library to a new exported name.
func renamedGlobalSeeds(part int) [][]step {
	never := `"diagnosticsDelay":"1h"`
	const r, s, l, m, t = "refs/r.go", "refs/s.go", "refs/lib/l.go", "refs/mid/m.go", "refs/top/t.go"
	const lt, xt = "refs/lib/l_test.go", "refs/lib/x_test.go"
	open := []step{opened(1, l, "go", 1, renameLib), opened(2, s, "go", 1, renameS), opened(3, m, "go", 1, renameMid)}
	renamed := func(id int, name, text, newName string) []step {
		return tokenAsks(id, text, true, func(id int, at string) step { return renameAt(id, name, at, newName) })
	}
	session := func(packages string) func(steps ...step) []step {
		return func(steps ...step) []step { return refsWith(packages, never, steps...) }
	}
	switch part {
	case 1:
		sessions := inHundreds(session(refsTested()), open, renamed(10, l, renameLib, "x"))
		return append(sessions, inHundreds(session(refsTested()), open, renamed(1000, l, renameLib, "Limit"))...)
	case 2:
		asks := append(renamed(10, s, renameS, "Renamed"), renamed(1000, m, renameMid, "Renamed")...)
		asks = append(asks, renamed(2000, r, refsR, "Renamed")...)
		asks = append(asks, renamed(3000, t, refsTop, "Renamed")...)
		asks = append(asks, renamed(4000, lt, refsLibTest, "Renamed")...)
		asks = append(asks, renamed(5000, xt, refsOuterTest, "Renamed")...)
		return inHundreds(session(refsTested()), open, asks)
	}
	sessions := inHundreds(session(refsAll), open, renamed(10, l, renameLib, "Renamed"))
	return append(sessions, inHundreds(session(refsTested()), open, renamed(1000, l, renameLib, "Renamed"))...)
}
