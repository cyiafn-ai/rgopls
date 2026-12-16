package main

// regroupedSeeds are sessions in the folder moves in which the files
// an editor opens make gopls want views of their own: a file for
// another system, which the view of the folder leaves out, opened,
// asked about and closed again; a file that a change makes one for
// another system and back; two files for two other systems; a module
// inside the folder's module, which an open module file makes; and
// settings that change while a file has a view of its own, after
// which gopls makes every view anew, one of the folder for each view
// it had. The go command lists the packages of the folder for every
// view.
func regroupedSeeds() [][]step {
	const (
		win    = "moves/tags/t_windows.go"
		tag    = "moves/tags/t.go"
		darwin = "moves/tags/t_darwin.go"
		inner  = "moves/full/f.go"
		gomod  = "moves/full/go.mod"
		soon   = `"diagnosticsDelay":"20ms"`
		never  = `"diagnosticsDelay":"1h"`
		asks   = `"capabilities":{"workspace":{"configuration":true}}`
	)
	stop := call("s", "shutdown")
	darwinText := "//go:build darwin\n\npackage tags\n\nvar D = W\n"
	windowsTag := "//go:build windows\n\n" + movesTag
	with := func(options, caps string, steps ...step) []step {
		session := viewed([]string{"moves"}, options, caps, steps...)
		session[0] = tool(typedLists(movesListed(false)))
		return session
	}
	plain := `"capabilities":{}`
	hoverW := hoverAt(3, win, placeOf(movesWin, "var W", 4))
	return [][]step{
		// A file for another system: its view, a hover in it, and
		// the view dropped when it closes.
		with(soon, plain, opened(1, win, "go", 1, movesWin), hoverW, shut(4, win), stop),
		with(never, plain, opened(1, win, "go", 1, movesWin), hoverW, shut(4, win), stop),
		// A change gives a file a build constraint and takes it away.
		with(soon, plain, opened(1, tag, "go", 1, movesTag),
			edited(2, tag, 2, whole(windowsTag)), edited(3, tag, 3, whole(movesTag)), stop),
		// Two files for two systems, closed one after the other.
		with(soon, plain, opened(1, win, "go", 1, movesWin), opened(2, darwin, "go", 1, darwinText),
			shut(3, win), shut(4, darwin), stop),
		// A module inside the module of the folder while its module
		// file is open.
		with(soon, plain, opened(1, inner, "go", 1, movesFull), opened(2, gomod, "go.mod", 1, "module example.com/full\n\ngo 1.27\n"),
			shut(3, gomod), shut(4, inner), stop),
		// Settings that change while a file has a view of its own.
		with(soon, asks, result(1, "null"), result(2, "null"), opened(3, win, "go", 1, movesWin),
			changed, result(3, "null"), result(4, `[{"hoverKind":"NoDocumentation"}]`), hoverAt(5, win, placeOf(movesWin, "var W", 4)), stop),
	}
}
