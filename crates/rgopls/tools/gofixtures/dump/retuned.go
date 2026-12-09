package main

// retunedSeeds are sessions in which the editor says that its settings
// changed while folders have views. gopls asks for the settings of
// the session and of each folder with a view, and makes every view
// anew when a folder has other settings than before. The go command
// tells the Go environment of a folder and fails at every list.
func retunedSeeds() [][]step {
	stop := call("s", "shutdown")
	plain := `"capabilities":{}`
	asks := `"capabilities":{"workspace":{"configuration":true}}`
	shows := `"capabilities":{"workspace":{"configuration":true},"window":{"workDoneProgress":true}}`
	soon := `"diagnosticsDelay":"20ms"`
	later := `"diagnosticsDelay":"1h"`
	null := answering(`"result":null`)
	says := func(settings string) step { return answering(`"result":[` + settings + `]`) }
	const a = "package mod\n"
	const flags = `{"buildFlags":["-x"]}`
	mod := []string{"mod"}
	tuned := func(id any) step { return call(id, "workspace/didChangeConfiguration", `{"settings":null}`) }
	open := opened(1, "mod/a.go", "go", 1, a)
	// A session with the folder mod whose go command tells another Go
	// when the setting env of the folder has the variable EXTRA at
	// extra: none, or one that gopls will drop.
	picky := func(extra string, env, tags reply, steps ...step) []step {
		choosy := loading(noList, noList)
		choosy.extra, choosy.envThere, choosy.tagsThere = extra, env, tags
		members := `"workspaceFolders":[` + folder(in("mod"), "mod") + `],"initializationOptions":{` + soon + `},` + asks
		first := []step{tool(choosy), call("i", "initialize", "{"+members+"}"), initialized, null}
		return append(first, steps...)
	}
	return [][]step{
		// An editor that cannot be asked has the settings it had.
		viewed(mod, soon, plain, open, tuned(2), stop),
		// The same answers leave the views alone.
		viewed(mod, soon, asks, null, open, tuned(2), null, null, tuned(3), says("{}"), says("{}"), stop),
		// Other settings for the folder make its view anew, with a
		// new number and nothing loaded, and the view is diagnosed.
		// The same settings again change nothing.
		viewed(mod, soon, asks, null, open, tuned(2), null, says(flags),
			edited(3, "mod/a.go", 2, whole(a+"\nvar X int\n")), tuned(4), null, says(flags), shut(5, "mod/a.go"), stop),
		// Other settings for the session are other settings for a
		// folder that says nothing of its own.
		viewed(mod, soon, asks, null, open, tuned(2), says(`{"gofumpt":true}`), null,
			tuned(3), says(`{"gofumpt":true}`), says(`{"gofumpt":true}`), tuned(4), null, says(`{"gofumpt":true}`), stop),
		// A map that the folder sets to nothing is not the map that
		// was never set, though both say the same.
		viewed(mod, soon, asks, null, tuned(1), null, says(`{"analyses":{}}`), tuned(2), null, says(`{"analyses":{}}`),
			tuned(3), says(`{"analyses":{}}`), says(`{"analyses":{}}`), tuned(4), says(`{"env":{}}`), null, stop),
		// A folder starts with a copy of the settings of its session,
		// and gopls's copy has no map without members: the folder that
		// then sets the same map to nothing has other settings.
		viewed(mod, soon+`,"analyses":{}`, asks, null, tuned(1), null, says(`{"analyses":{}}`),
			tuned(2), null, says(`{"analyses":{}}`), stop),
		// What is refused of the settings is shown, and the rest is
		// taken.
		viewed(mod, soon, asks, null, open, tuned(2), says(`{"gofumpt":1}`), says(`{"gofumpt":2,"buildFlags":["-y"]}`), stop),
		// The editor refuses to say, for the session or for the
		// folder: the views stay.
		viewed(mod, soon, asks, null, open, tuned(2), answering(`"error":{"code":7,"message":"no"}`),
			tuned(3), says(`{"gofumpt":true}`), answering(`"error":{"code":7,"message":"not this one"}`),
			tuned(4), null, null, stop),
		// The go command is asked for the Go environment of each
		// folder with the new settings. If it does not tell, the
		// views stay, and the next change is one again.
		picky("fail", reply{err: "go: no go today\n", code: 3}, goodTags,
			open, tuned(2), null, says(`{"env":{"EXTRA":"fail"}}`), tuned(3), null, says(`{"env":{"EXTRA":"fail"}}`),
			tuned(4), null, says(flags), stop),
		// The user is told of a Go that gopls will drop when the new
		// settings find one.
		picky("old", goodEnv, reply{out: "[go1.1 go1.19]\n"},
			tuned(1), null, says(`{"env":{"EXTRA":"old"}}`), tuned(2), null, says(`{"env":{"EXTRA":"old"}}`),
			tuned(3), says(`{"env":{"EXTRA":"old"}}`), says(`{"env":{"EXTRA":"old"}}`), stop),
		// With a diagnosis that waits for an hour, the packages of
		// the new view are asked for at once all the same. gopls
		// remembers the view that went for the open file, so that a
		// change to the file is a change to no view.
		viewed(mod, later, asks, null, open, tuned(2), null, says(flags),
			edited(3, "mod/a.go", 2, whole(a+"\n// c\n")), edited(4, "mod/a.go", 3, whole("package other\n")), stop),
		// Once the new view is diagnosed, gopls has forgotten that.
		viewed(mod, soon, asks, null, open, tuned(2), null, says(flags),
			edited(3, "mod/a.go", 2, whole(a+"\n// c\n")), edited(4, "mod/a.go", 3, whole("package other\n")), stop),
		// With no file open, there is no error to show.
		viewed(mod, soon, asks, null, tuned(1), null, says(flags), open, stop),
		// The work of the diagnosis is told to an editor that asked
		// to hear of all work, and the error of the new view is news
		// of the work that shows the error of the old one.
		viewed(mod, soon+`,"verboseWorkDoneProgress":true`, shows, null, null, null, null,
			open, null, null, tuned(2), null, null, says(flags), tuned(3), null, null, says(flags), stop),
		// A session that was shut down has no views to ask for.
		viewed(mod, soon, asks, null, stop, tuned(1), says(`{"gofumpt":true}`)),
		// Two folders are asked in turn. What follows when one has
		// other settings is in no seed: gopls asks for the packages
		// of both views at once, and numbers the two loads as they
		// come.
		viewed([]string{"mod", "sub"}, later, asks, null, null, tuned(1), null, says("{}"), says("{}"),
			tuned(2), null, null, answering(`"error":{"code":7,"message":"no"}`), stop),
	}
}
