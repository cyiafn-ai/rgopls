package main

// wishes are values of initializationOptions, the settings an editor
// sends with its initialize. Two of the settings change gopls's answer:
// pullDiagnostics adds diagnosticProvider and semanticTokens adds
// semanticTokensProvider. What gopls refuses it shows the user once
// initialized has come. No value names one ending twice, because the
// order of a Go map then decides which is read. The sessions of
// progress.go show what verboseWorkDoneProgress does.
var wishes = []string{
	`{"pullDiagnostics":true}`,
	`{"semanticTokens":true}`,
	`{"pullDiagnostics":true,"semanticTokens":true,"hoverKind":"x"}`,
	`{"gopls.pullDiagnostics":true,"a.b.semanticTokens":true}`,
	`{"pullDiagnostics":true,"semanticTokens":false,"pullDiagnostics":false,"semanticTokens":true}`,
	`{"pullDiagnostics":1,"semanticTokens":"true"}`,
	`{"nosuch":1,"hoverKind":"<x> & \"y\"\t","local":5}`,
	`{"experimentalWorkspaceModule":true}`,
	`{"noSemanticString":true,"allowModfileModifications":false}`,
	`{"env":{"GOFLAGS":"-mod=mod"},"buildFlags":["-tags=x"],"staticcheck":true,"gofumpt":true,"analyses":{"unusedparams":true},"fileWatcher":"fsnotify","telemetryPrompt":true}`,
	`{"fileWatcher":"poll","symbolMatcher":"FUZZY","completionBudget":"1h","codelenses":{"test":true}}`,
	`{"verboseWorkDoneProgress":true}`,
	`5`,
	`"x"`,
	`[{"pullDiagnostics":true}]`,
	`true`,
	`null`,
	`{}`,
}

// A session that starts with an initialize that carries the settings
// options, from an editor that announces capabilities (the members of
// that object).
func configured(options, capabilities string, rest ...step) []step {
	params := `{"initializationOptions":` + options + `,"capabilities":{` + capabilities + `}}`
	return append([]step{call("i", "initialize", params)}, rest...)
}

// configuredSeeds are sessions that each start with one of the wishes,
// and sessions that show when gopls reads the settings and when it
// shows what it refused.
func configuredSeeds() [][]step {
	const (
		asks     = `"workspace":{"configuration":true}`
		all      = `"workspace":{"configuration":true,"didChangeConfiguration":{"dynamicRegistration":true},"didChangeWatchedFiles":{"dynamicRegistration":true}}`
		wrong    = `{"hoverKind":"x","pullDiagnostics":true}`
		pulls    = `{"pullDiagnostics":true}`
		noTokens = `{"semanticTokens":false}`
	)
	var seeds [][]step
	for _, options := range wishes {
		seeds = append(seeds, configured(options, "", initialized, call("s", "shutdown")))
	}
	return append(seeds,
		// The tokens are offered to an editor that can be asked for its
		// settings, whatever the setting says now.
		configured(noTokens, asks, initialized, call("s", "shutdown")),
		// What gopls refused comes before what it registers.
		configured(wrong, all, initialized, result(1, "null"), result(2, "null"), call("s", "shutdown"), exit),
		configured(wrong, all, call(5, "initialized", "{}"), refusal(1, 7, "no"), refusal(2, 7, "no"), call("s", "shutdown")),
		// It is shown once, and not at all without initialized.
		configured(wrong, "", call("s", "shutdown"), call(5, "initialized", "{}")),
		configured(wrong, "", initialized, call(5, "initialized", "{}"), call("s", "shutdown")),
		// An initialize that is refused sets nothing: one out of turn,
		// one after initialized, one with parameters that do not fit.
		[]step{initialize, call("i", "initialize", `{"initializationOptions":`+wrong+`}`), initialized, call("s", "shutdown")},
		[]step{initialized, result(1, "null"), result(2, "null"), call("i", "initialize", `{"initializationOptions":`+wrong+`}`), call(5, "initialized")},
		[]step{call("i", "initialize", `{"initializationOptions":`+wrong+`,"capabilities":5}`), call("j", "initialize", `{"initializationOptions":`+pulls+`}`), initialized},
		// The member twice, and under another spelling.
		[]step{call("i", "initialize", `{"initializationOptions":`+pulls+`,"initializationOptions":{"semanticTokens":true}}`), initialized},
		[]step{call("i", "initialize", `{"initializationOptions":`+wrong+`,"initializationOptions":null}`), initialized},
		[]step{call("i", "initialize", `{"InitializationOptions":`+wrong+`}`), initialized},
	)
}

// changed is the notification that the settings changed. gopls does
// not read the settings in it: it asks the editor for them with a
// workspace/configuration, if the editor answers those.
var changed = note("workspace/didChangeConfiguration", `{"settings":null}`)

// changeSeeds are sessions in which the settings change: what the
// editor answers when gopls asks for them, and when gopls shows what it
// refuses of them. Before initialize gopls takes the editor for one
// that answers.
func changeSeeds() [][]step {
	const (
		asks  = `"workspace":{"configuration":true}`
		all   = `"workspace":{"configuration":true,"didChangeConfiguration":{"dynamicRegistration":true},"didChangeWatchedFiles":{"dynamicRegistration":true}}`
		wrong = `[{"hoverKind":"x"}]`
	)
	change := func(id int) step {
		return call(id, "workspace/didChangeConfiguration", `{"settings":{"gopls":{"hoverKind":"y"}}}`)
	}
	seeds := [][]step{
		// An editor that cannot be asked is not asked.
		{initialize, initialized, changed, change(5), call("s", "shutdown")},
		// What gopls refuses it shows at once after initialized, at
		// initialized before it, and never after shutdown.
		configured("{}", asks, initialized, changed, result(1, wrong), call("s", "shutdown")),
		configured("{}", asks, changed, result(1, wrong), changed, result(2, `[{"nosuch":1}]`), initialized, call("s", "shutdown")),
		configured("{}", asks, initialized, call("s", "shutdown"), changed, result(1, wrong), call(5, "initialized")),
		{changed, result(1, wrong), initialized, result(2, "null"), result(3, "null"), call("s", "shutdown")},
		{change(5), result(1, `[{"pullDiagnostics":true}]`), change(6), result(2, wrong), exit},
		// It asks after what it registered, and again for every change.
		configured(`{"hoverKind":"x"}`, all, initialized, result(1, "null"), result(2, "null"), changed, result(3, wrong), changed, result(4, wrong)),
		// The editor refuses, or the request is cancelled meanwhile.
		configured("{}", asks, initialized, change(5), refusal(1, -32601, "no <settings>"), changed, refusal(2, 7, "no")),
		configured("{}", asks, initialized, change(5), call("c1", "$/cancelRequest", `{"id":5}`), result(1, wrong), call("s", "shutdown")),
		configured("{}", asks, initialized, change(5), note("$/cancelRequest", `{"id":5}`), refusal(1, -32800, "cancelled"), call("s", "shutdown")),
		// Parameters that do not fit come before all of it.
		configured("{}", asks, initialized, call(5, "workspace/didChangeConfiguration", "5"), call(6, "workspace/didChangeConfiguration"), result(1, "[]")),
	}
	// What the editor can answer: every element is settings of its own.
	for _, answer := range []string{
		"null", "[]", "[null]", `[{}]`, `[5]`, `["x",[],true]`, `[{"hoverKind":"x"},null,{"nosuch":1,"local":5},{"pullDiagnostics":true}]`,
		`[{"gopls.hoverKind":"x","semanticTokens":true}]`, "{}", "5", `"x"`, "true", `[1e999]`, `[{"env":{"a":1e999}}]`, `[{"analyses":[1e999]}]`,
	} {
		seeds = append(seeds, configured("{}", asks, initialized, change(5), result(1, answer), call("s", "shutdown")))
	}
	return seeds
}
