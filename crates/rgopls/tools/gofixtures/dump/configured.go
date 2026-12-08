package main

// wishes are values of initializationOptions, the settings an editor
// sends with its initialize. Two of the settings change gopls's answer:
// pullDiagnostics adds diagnosticProvider and semanticTokens adds
// semanticTokensProvider. What gopls refuses it shows the user once
// initialized has come. No value names one ending twice, because the
// order of a Go map then decides which is read, and none sets
// verboseWorkDoneProgress, which starts work-done progress.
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
