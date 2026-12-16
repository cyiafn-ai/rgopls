package main

import "strings"

// The folder moves, in which an editor renames packages at their
// package clauses: a library with a test inside it and one outside
// it, a note and a package below it; a package that imports it by its
// name, with a declaration of a name that the renamed library would
// take; one that imports it with a name of its own; an internal
// package; a package that imports the library, the package below it
// and the internal package, whose name a renamed library would take;
// a package whose name is not its directory's; one with a
// file that the build leaves out; a package that a replace line of
// the go.mod names; a directory with files and one with only an empty
// directory in it.
const (
	movesMod  = "module example.com/moves\n\ngo 1.27\n\nreplace example.com/vend => ./vend\n"
	movesRoot = "// Package moves is the root.\npackage moves\n"
	movesLib  = "// Package lib lends.\npackage lib\n\n// Name names.\nfunc Name() string { return \"lib\" }\n"
	movesIn   = "package lib\n\nfunc inner() string { return Name() }\n"
	movesOut  = "package lib_test\n\nimport \"example.com/moves/lib\"\n\nvar X = lib.Name()\n"
	movesSub  = "package sub\n\nimport \"example.com/moves/lib\"\n\nvar S = lib.Name()\n"
	movesUse  = "package use\n\nimport \"example.com/moves/lib\"\n\nvar two = 2\n\n// U uses [lib.Name].\nvar U = lib.Name() + \"u\"\n"
	movesMore = "package use\n\nimport l \"example.com/moves/lib\"\n\nvar M = l.Name() + string(rune(two1))\n\nvar two1 = 1\n"
	movesKeep = "package keep\n\nimport \"example.com/moves/internal/deep\"\n\nvar K = deep.D\n"
	movesDeep = "package deep\n\n// D is deep.\nvar D = 1\n"
	movesTop  = "package top\n\nimport (\n\t\"example.com/moves/internal/deep\"\n\t\"example.com/moves/lib\"\n\t\"example.com/moves/lib/sub\"\n)\n\nvar T = lib.Name() + sub.S + string(rune(deep.D))\n"
	movesOdd  = "package other\n\nvar O = 1\n"
	movesTag  = "package tags\n\nvar T = 1\n"
	movesWin  = "//go:build windows\n\npackage tags\n\nvar W = 1\n"
	movesVend = "package vend\n\nvar V = 1\n"
	movesFull = "package full\n"
)

// movesFiles are the files of the folder moves, by their names below
// the workspace. A name that ends in a slash is a directory.
func movesFiles() map[string]string {
	return map[string]string{
		"moves/go.mod":             movesMod,
		"moves/root.go":            movesRoot,
		"moves/lib/l.go":           movesLib,
		"moves/lib/l_test.go":      movesIn,
		"moves/lib/x_test.go":      movesOut,
		"moves/lib/notes.txt":      "notes\n",
		"moves/lib/sub/s.go":       movesSub,
		"moves/use/u.go":           movesUse,
		"moves/use/more.go":        movesMore,
		"moves/keep/k.go":          movesKeep,
		"moves/internal/deep/d.go": movesDeep,
		"moves/top/t.go":           movesTop,
		"moves/odd/o.go":           movesOdd,
		"moves/tags/t.go":          movesTag,
		"moves/tags/t_windows.go":  movesWin,
		"moves/vend/v.go":          movesVend,
		"moves/full/f.go":          movesFull,
		"moves/empty/deeper/":      "",
		"moves/lone/sub/":          "",
	}
}

// movesPackage is a package of the module of the folder moves as the
// go command lists it, as refsPackage does for the folder refs.
func movesPackage(path, variant, name string, files []string, more string) string {
	importPath, dir := "example.com/moves", workspace+"/moves"
	if path != "" {
		importPath, dir = importPath+"/"+path, dir+"/"+path
	}
	if strings.HasSuffix(name, "_test") {
		importPath += "_test"
	}
	list := `["` + strings.Join(files, `","`) + `"]`
	module := `"Module":{"Path":"example.com/moves","Main":true,"Dir":"` + workspace + `/moves","GoMod":"` + workspace + `/moves/go.mod","GoVersion":"1.27"}`
	return `{"ImportPath":"` + importPath + variant + `","Dir":"` + dir + `","Name":"` + name + `","GoFiles":` + list + `,"CompiledGoFiles":` + list + `,` + module + more + `}` + "\n"
}

// movesListed is what the go command lists in the folder moves, with
// the tests of the library when tested.
func movesListed(tested bool) string {
	const lib = "example.com/moves/lib"
	listed := movesPackage("", "", "moves", []string{"root.go"}, "") +
		movesPackage("lib", "", "lib", []string{"l.go"}, "") +
		movesPackage("lib/sub", "", "sub", []string{"s.go"}, `,"Imports":["`+lib+`"]`) +
		movesPackage("use", "", "use", []string{"more.go", "u.go"}, `,"Imports":["`+lib+`"]`) +
		movesPackage("keep", "", "keep", []string{"k.go"}, `,"Imports":["example.com/moves/internal/deep"]`) +
		movesPackage("internal/deep", "", "deep", []string{"d.go"}, "") +
		movesPackage("top", "", "top", []string{"t.go"}, `,"Imports":["example.com/moves/internal/deep","`+lib+`","`+lib+`/sub"]`) +
		movesPackage("odd", "", "other", []string{"o.go"}, "") +
		movesPackage("tags", "", "tags", []string{"t.go"}, `,"IgnoredGoFiles":["t_windows.go"]`) +
		movesPackage("vend", "", "vend", []string{"v.go"}, "") +
		movesPackage("full", "", "full", []string{"f.go"}, "")
	if !tested {
		return listed
	}
	const forTest = " [example.com/moves/lib.test]"
	inner := movesPackage("lib", forTest, "lib", []string{"l.go", "l_test.go"}, `,"ForTest":"`+lib+`"`)
	outer := movesPackage("lib", forTest, "lib_test", []string{"x_test.go"},
		`,"ForTest":"`+lib+`","Imports":["`+lib+forTest+`"],"ImportMap":{"`+lib+`":"`+lib+forTest+`"}`)
	return listed + inner + outer
}

// movesWith is a session in the folder moves with a go command that
// lists packages, the settings options and an editor that can rename
// files.
func movesWith(tested bool, options string, steps ...step) []step {
	files := `"capabilities":{"workspace":{"workspaceEdit":{"resourceOperations":["rename","delete"]}}}`
	session := viewed([]string{"moves"}, options, files, steps...)
	session[0] = tool(typedLists(movesListed(tested)))
	return session
}

// renamedPackageSeeds are sessions in which an editor renames the
// packages of the folder moves at their package clauses: to the name
// it has, to a new name, to a name that a directory already has, to
// a test package, by a path in the module, outside it, relative, into
// an internal directory, onto a directory with files and an empty
// one, with names Go refuses; the package at the module's root, one
// whose name is not its directory's, one with a file the build leaves
// out, the target of a replace line; with the tests of the library
// listed and not, and with renameMovesSubpackages on and off. Last,
// after a change to the imports of a file and after a new file of a
// package that imports it, which gopls loads again first, the library
// is renamed once more each time.
func renamedPackageSeeds() [][]step {
	type ask struct{ name, text, newName string }
	const l, u, m = "moves/lib/l.go", "moves/use/u.go", "moves/use/more.go"
	asks := []ask{
		{l, movesLib, "lib"}, {l, movesLib, "two"}, {l, movesLib, "shelf"}, {l, movesLib, "full"},
		{l, movesLib, "empty"}, {l, movesLib, "lone"}, {l, movesLib, "lib_test"}, {l, movesLib, "1x"},
		{l, movesLib, "example.com/moves/lib"}, {l, movesLib, "example.com/moves/shelf/books"},
		{l, movesLib, "example.com/moves/internal/lib"}, {l, movesLib, "example.com/other/lib"},
		{l, movesLib, "example.com/moves/full"}, {l, movesLib, "example.com/moves/empty"},
		{l, movesLib, "example.com/moves/x$y"}, {l, movesLib, "../rel"}, {l, movesLib, "./rel"},
		{l, movesLib, "example.com/moves/lib/sub/lib"}, {l, movesLib, "example.com/moves"},
		{l, movesLib, "fmt"}, {l, movesLib, "use"},
		{"moves/lib/x_test.go", movesOut, "books"}, {"moves/lib/sub/s.go", movesSub, "example.com/moves/subs"},
		{"moves/internal/deep/d.go", movesDeep, "example.com/moves/deeper"},
		{"moves/internal/deep/d.go", movesDeep, "example.com/moves/keep/internal/deep"},
		{"moves/root.go", movesRoot, "base"}, {"moves/odd/o.go", movesOdd, "example.com/moves/even"},
		{"moves/odd/o.go", movesOdd, "even"}, {"moves/tags/t.go", movesTag, "labels"},
		{"moves/vend/v.go", movesVend, "seller"}, {"moves/vend/v.go", movesVend, "example.com/moves/shop/vend"},
		{u, movesUse, "user"}, {m, movesMore, "example.com/moves/users"},
		{l, movesLib, "deep"}, {l, movesLib, "example.com/movesx/lib"}, {l, movesLib, "example.com/moves/a//b"},
		{u, movesUse, "example.com/moves/use/inner"},
	}
	open := []step{opened(1, l, "go", 1, movesLib), opened(2, u, "go", 1, movesUse), opened(3, m, "go", 1, movesMore)}
	var steps []step
	for i, a := range asks {
		at := placeOf(a.text, "package ", 8)
		steps = append(steps, renameAt(10+i, a.name, at, a.newName))
	}
	const k = "moves/keep/k.go"
	imports := strings.Replace(movesKeep, "import \"example.com/moves/internal/deep\"", "import (\n\t\"example.com/moves/internal/deep\"\n\t_ \"example.com/moves/lib\"\n)", 1)
	steps = append(steps, opened(60, k, "go", 1, movesKeep), edited(61, k, 2, whole(imports)),
		renameAt(62, l, placeOf(movesLib, "package ", 8), "shelf"),
		opened(63, "moves/use/new.go", "go", 1, "package use\n"), renameAt(64, l, placeOf(movesLib, "package ", 8), "books"))
	never := `"diagnosticsDelay":"1h"`
	var sessions [][]step
	for _, tested := range []bool{false, true} {
		for _, options := range []string{never, never + `,"renameMovesSubpackages":true`} {
			sessions = append(sessions, movesWith(tested, options, append(append(append([]step{}, open...), steps...), call("s", "shutdown"))...))
		}
	}
	return sessions
}
