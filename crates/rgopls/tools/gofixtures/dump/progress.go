package main

// progressSeeds are sessions with the setting verboseWorkDoneProgress,
// which makes gopls tell the editor about work of its own: the first
// load of the workspace and the look at the telemetry prompt after
// initialized, and the diagnostics after a change of the settings. An
// editor with window.workDoneProgress is asked to make a token for each
// and gets the begin and the end under it. Any other is shown a
// message at the start and one at the end. gopls makes the tokens up,
// so the recorder writes their places instead.
func progressSeeds() [][]step {
	const (
		loud    = `{"verboseWorkDoneProgress":true}`
		reports = `"window":{"workDoneProgress":true}`
		asks    = reports + `,"workspace":{"configuration":true}`
		all     = reports + `,"workspace":{"configuration":true,"didChangeConfiguration":{"dynamicRegistration":true},"didChangeWatchedFiles":{"dynamicRegistration":true}}`
	)
	done := func(id int) step { return result(id, "null") }
	change := func(id int) step { return call(id, "workspace/didChangeConfiguration", "{}") }
	cancel := func(id int, token string) step {
		return call(id, "window/workDoneProgress/cancel", `{"token":`+token+`}`)
	}
	stop := call("s", "shutdown")
	return [][]step{
		// An editor without work-done progress is shown messages.
		configured(loud, "", initialized, stop),
		configured(loud, `"window":{"workDoneProgress":false}`, call(5, "initialized", "{}"), stop, exit),
		// One with it makes two tokens: the load, then the prompt.
		configured(loud, reports, initialized, done(1), done(2), stop),
		configured(loud, reports, call(5, "initialized", "{}"), done(1), done(2), stop, exit),
		// The load ends after the files are watched, and the prompt is
		// looked at after everything is registered.
		configured(loud, all, call(5, "initialized", "{}"), done(1), done(2), done(3), done(4), stop),
		// A token the editor refuses is logged, and nothing is said of
		// that work.
		configured(loud, reports, initialized, refusal(1, -32601, "no <tokens>"), refusal(2, 7, "no"), stop),
		configured(loud, all, call(5, "initialized", "{}"), refusal(1, 7, "no"), done(2), done(3), done(4)),
		// The prompt is not looked at when the editor refuses to hear of
		// changed settings, which fails initialized.
		configured(loud, all, call(5, "initialized", "{}"), done(1), refusal(2, 7, "no watch"), refusal(3, 7, "no settings"), stop),
		// Without the setting there is no progress, and what gopls
		// refuses of the settings is shown first.
		configured("{}", reports, initialized, stop),
		configured(`{"verboseWorkDoneProgress":true,"hoverKind":"x"}`, reports, initialized, done(1), done(2)),
		// A change of the settings reports the diagnostics that follow
		// it: before it asks for the settings, and to the end whatever
		// the editor answers, also when it cannot be asked.
		configured(loud, asks, initialized, done(1), done(2), change(6), done(3), result(4, "[]"), stop),
		configured(loud, asks, initialized, done(1), done(2), change(6), done(3), refusal(4, 7, "no"), stop),
		configured(loud, asks, initialized, done(1), done(2), change(6), refusal(3, 7, "no token"), result(4, "[]"), stop),
		configured(loud, reports, initialized, done(1), done(2), change(6), done(3), stop),
		// A request that is cancelled still gets its token, tells the
		// start, and then gives up what else it would ask the editor.
		configured(loud, all, call(5, "initialized", "{}"), note("$/cancelRequest", `{"id":5}`), done(1), stop),
		configured(loud, asks, initialized, done(1), done(2), change(6), call("c", "$/cancelRequest", `{"id":6}`), done(3), stop),
		configured(loud, asks, initialized, done(1), done(2), change(6), done(3), note("$/cancelRequest", `{"id":6}`), stop),
		// The change that turns the setting on reports nothing yet,
		// and the one that turns it off still does.
		configured("{}", asks, initialized, changed, result(1, `[{"verboseWorkDoneProgress":true}]`), changed, done(2), result(3, `[{"verboseWorkDoneProgress":false}]`), changed, result(4, "[]")),
		// Before initialize gopls takes the editor for one without
		// work-done progress.
		{changed, result(1, `[{"verboseWorkDoneProgress":true}]`), initialized, done(2), done(3), stop},
		// Nobody can cancel work that is not there.
		{cancel(1, `"x"`), cancel(2, "5"), cancel(3, "null"), cancel(4, "true"), cancel(7, `"<\"q\">\n"`), cancel(8, "1e30"), cancel(9, "-0.5")},
		{call(1, "window/workDoneProgress/cancel", "{}"), call(2, "window/workDoneProgress/cancel"), call(3, "window/workDoneProgress/cancel", "5"), note("window/workDoneProgress/cancel", `{"token":"x"}`), initialize, cancel(4, `"x"`), stop, cancel(5, `"x"`)},
		configured(loud, reports, initialized, done(1), done(2), cancel(7, `"1"`), cancel(8, `"$1"`), stop),
	}
}
