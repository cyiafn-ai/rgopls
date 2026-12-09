package main

import "strings"

// listedFar is a package of the module far with the path, as the go
// command lists it, with more members.
func listedFar(path, more string) string {
	name := path[strings.LastIndex(path, "/")+1:]
	if cut := strings.Index(name, " "); cut >= 0 {
		name = name[:cut]
	}
	return `{"ImportPath":"` + path + `","Dir":"/` + path + `","Name":"` + name + `","GoFiles":["` + name + `.go"],"CompiledGoFiles":["` + name + `.go"],"Module":{"Path":"far","Dir":"/far","GoMod":"/far/go.mod"}` + more + "}\n"
}

// What the go command lists of packages that gopls asks for again
// after a change: the error of a package, a package that is not
// there as the command lists it for the one that imports it, a
// package that imports it, two packages with errors among others
// that import one another, a package with an error beside those the
// command builds to test it, and a package with a file in the
// module of the workspace work, which the view of that workspace
// does not work on.
const (
	listedWrong = `,"Error":{"Err":"bad"}`
	listedGone  = `{"ImportPath":"far/gone","DepOnly":true,"Error":{"Err":"none"}}` + "\n"
	heldPackage = `{"ImportPath":"far/p","Dir":"/far/p","Name":"p","GoFiles":["` + workspace + `/work/m/p.go"],"CompiledGoFiles":["` + workspace + `/work/m/p.go"],"Module":{"Path":"far","Dir":"/far","GoMod":"/far/go.mod"}}` + "\n"
)

var (
	lackingList = listedFar("far/p", `,"Imports":["far/gone"]`) + listedGone + builtinPackage
	threeList   = listedFar("far/b", listedWrong) + listedFar("far/a", listedWrong+`,"Imports":["far/c"]`) + listedFar("far/c", "") +
		listedFar("far/d", `,"Imports":["far/a"]`) + listedFar("far/e", `,"Imports":["far/d"]`) + builtinPackage
	testedList = listedFar("far/p", listedWrong) + listedFar("far/p [far/p.test]", `,"ForTest":"far/p"`) +
		listedFar("far/p_test [far/p.test]", listedWrong+`,"ForTest":"far/p"`) + listedFar("far/q [far/p.test]", listedWrong+`,"ForTest":"far/p"`) +
		listedFar("far/r [far/s.test]", listedWrong+`,"ForTest":"far/s"`) + builtinPackage
)

// reloadedSeeds are sessions in which a change makes packages of a
// view stale: gopls drops them from its graph and asks the go command
// for them again by their paths. None of the packages is one a view
// works on, because gopls checks the types of such a package.
func reloadedSeeds() [][]step {
	stop := call("s", "shutdown")
	plain := `"capabilities":{}`
	soon := `"diagnosticsDelay":"20ms"`
	loud := soon + `,"verboseOutput":true`
	lists := func(packages string) standIn { return loading(goodSizes, reply{out: packages}) }
	with := func(s standIn, names []string, options, caps string, steps ...step) []step {
		session := viewed(names, options, caps, steps...)
		session[0] = tool(s)
		return session
	}
	mod := []string{"mod"}
	bad := strings.Replace(farPackage, `"Name":"p"`, `"Name":"p","Error":{"Err":"bad"}`, 1)
	erring := lists(bad + builtinPackage)
	const imports = "package x\n\nimport \"fmt\"\n"
	const x = "package x\n"
	// A file without a package that loses its import.
	unimports := []step{opened(1, "mod/x/x.go", "go", 1, imports), edited(2, "mod/x/x.go", 2, whole(x)), edited(3, "mod/x/x.go", 3, whole(x+"\nvar X int\n"))}
	then := func(s standIn, options string, steps ...step) []step {
		return with(s, mod, options, plain, append(append([]step{}, steps...), stop)...)
	}
	path := `*' far/p'`
	of, wrong, gone := listedFar, listedWrong, listedGone
	lacking := lists(lackingList)
	// A package that lacks an import, and lacks it again whenever it
	// is asked for.
	stillLacking := lacking.For(path, reply{out: of("far/p", `,"Imports":["far/gone"]`) + gone})
	// A file that is new to the view.
	comes := []step{opened(1, "mod/x/x.go", "go", 1, x), edited(2, "mod/x/x.go", 2, whole(x+"\nvar X int\n"))}
	three, tested := lists(threeList), lists(testedList)
	inside := lists(heldPackage+builtinPackage).For(path, reply{out: heldPackage})
	// A file without a package beside that file, and what it says
	// next.
	besides := func(first, next string) []step {
		return []step{opened(1, "work/m/x.go", "go", 1, first), edited(2, "work/m/x.go", 2, whole(next)), stop}
	}
	// The sums of the module of the folder, saved with another text
	// than the disk holds: gopls asks the user about a module file
	// that is saved.
	resaved := []step{opened(1, "mod/go.sum", "go.sum", 1, "x\n"), saved(2, "mod/go.sum"), opened(3, "mod/x/x.go", "go", 1, x)}
	return [][]step{
		// A package with an error is asked for again by its path when
		// a file may have lost an import: the go command lists it
		// without the error, with it, lists nothing, or fails.
		then(erring.For(path, reply{out: farPackage}), soon, unimports...),
		then(erring.For(path, reply{out: farPackage}), loud, unimports...),
		then(erring.For(path, reply{out: bad}), soon, unimports...),
		then(erring.For(path, reply{}), soon, unimports...),
		then(erring.For(path, reply{err: "go: no such package\n", code: 1}), soon, unimports...),
		// It lists another package than was asked for.
		then(erring.For(path, reply{out: of("far/z", "")}), loud, unimports...),
		// A package that lacks an import is asked for again when a
		// file comes that the view has not read.
		then(lacking.For(path, reply{out: of("far/p", "")}), loud, comes...),
		then(stillLacking, loud, comes...),
		// The packages that import a stale package, however far, are
		// stale with it, and all are asked for in the order of their
		// paths.
		then(three.For(`*' far/a '*`, reply{out: of("far/a", "") + of("far/d", `,"Imports":["far/a"]`)}), loud, unimports...),
		// A package built for the test of another is asked for with
		// that one.
		then(tested.For(path+`*`, reply{out: of("far/p", "")}), loud, unimports...),
		// A file without a package makes the packages of the files
		// beside it stale when it says another package or other
		// imports, and not when it says the same.
		with(inside, []string{"work"}, loud, plain, besides(x, "package y\n")...),
		with(inside, []string{"work"}, loud, plain, besides(x, imports)...),
		with(inside, []string{"work"}, loud, plain, besides(x, x+"\nvar X int\n")...),
		// When the sums of the module of a view change on disk, every
		// package is stale and the view is asked for all of them
		// anew. One that does not come back is asked for by its path.
		then(lists(farPackage+builtinPackage), loud, resaved...),
		then(lists(farPackage+builtinPackage).Once(`*`, reply{out: farPackage + of("far/q", "") + builtinPackage}).For(`*' far/q'`, reply{out: of("far/q", "")}), loud, resaved...),
		then(lists(farPackage+builtinPackage).Once(`*`, reply{out: farPackage + of("far/q", "") + builtinPackage}).For(`*' far/q'`, reply{}), loud, resaved...),
		// A saved file that is closed is compared with the disk by
		// its text: sums that the disk does not hold change once more
		// when they are closed, and sums that it holds do not, nor do
		// sums that are opened as the disk holds them.
		then(lists(farPackage+builtinPackage), loud, opened(1, "mod/go.sum", "go.sum", 1, "x\n"), saved(2, "mod/go.sum"), shut(3, "mod/go.sum")),
		with(lists(farPackage+builtinPackage), []string{"two/in"}, loud, plain,
			opened(1, "two/in/go.sum", "go.sum", 1, "x\n"), saved(2, "two/in/go.sum"), shut(3, "two/in/go.sum"),
			opened(4, "two/in/go.sum", "go.sum", 1, sumsOnDisk), shut(5, "two/in/go.sum"),
			opened(6, "two/in/go.sum", "go.sum", 1, "x\n"), edited(7, "two/in/go.sum", 2, whole(sumsOnDisk)), shut(8, "two/in/go.sum"), stop),
		with(lists(farPackage+builtinPackage), []string{"two/in"}, loud, plain,
			opened(1, "two/in/go.sum", "go.sum", 1, sumsOnDisk), saved(2, "two/in/go.sum"), shut(3, "two/in/go.sum"), stop),
		// A file that was closed and is not on disk is new to the
		// view when it is opened again, whatever the view said of it
		// meanwhile: a package that lacks an import is asked for. A
		// file that goes is not new, also to a view that was made
		// while it was open, and nor is the module file of the view.
		then(stillLacking, loud, opened(1, "mod/n.txt", "go", 1, x), shut(2, "mod/n.txt"), opened(3, "mod/n.txt", "go", 1, x)),
		then(stillLacking, loud, opened(1, "mod/n.txt", "go", 1, x),
			moved(2, folder(in("two/in"), "two/in"), ""), shut(3, "mod/n.txt")),
		then(stillLacking, loud, opened(1, "mod/go.mod", "go.mod", 1, "module example.com/mod\n\ngo 1.27\n")),
		// A file outside the folder has no view of its own: gopls
		// waits for every view, which asks for its stale packages,
		// before it asks about the file.
		then(stillLacking, loud, opened(1, "two/u.go", "go", 1, x)),
		// A view of one directory asks for the directory again, and
		// goes on asking while the package does not come back.
		with(erring.For(`*' ./'`, reply{}).Once(`*`, reply{out: bad + of("far/q", wrong)}), []string{"sub"}, loud, plain,
			opened(1, "sub/x.go", "go", 1, imports), edited(2, "sub/x.go", 2, whole(x)), edited(3, "sub/x.go", 3, whole(x+"\nvar X int\n")), stop),
		// It asks once more when a file outside is opened, for which
		// gopls waits for every view.
		with(erring.For(`*' ./'`, reply{}).Once(`*`, reply{out: bad + of("far/q", wrong)}), []string{"sub"}, loud, plain,
			opened(1, "sub/x.go", "go", 1, imports), edited(2, "sub/x.go", 2, whole(x)), shut(3, "sub/x.go"),
			opened(4, "mod/a.go", "go", 1, x), stop),
	}
}
