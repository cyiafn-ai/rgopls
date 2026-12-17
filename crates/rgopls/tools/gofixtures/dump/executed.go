package main

import (
	"fmt"
	"math/rand"
)

// executeWith asks gopls to run the command with the parameters params.
func executeWith(id any, params string) step {
	return call(id, "workspace/executeCommand", params)
}

// executeAt asks gopls to run the fix fix at span of the file name,
// and to answer its edits or send them to the editor as resolve says.
func executeAt(id any, name, span, fix string, resolve bool) step {
	return executeWith(id, `{"command":"gopls.apply_fix","arguments":[`+fixArgs(name, span, fix, resolve)+`]}`)
}

// applied is the editor's answer to gopls's call to apply edits.
var applied = answering(`"result":{"applied":true}`)

// executedSeeds are sessions in which an editor runs commands, in parts
// that each fit a file of the gate: the requests that test the rules of
// executeCommand, gopls.lsp and command/resolve, then the fixes of
// lines and ifs at every node of resolveKinds and the extractions at
// every node of extractKinds, whose edits gopls answers, so that its
// errors show.
func executedSeeds(part int) [][]step {
	stop := call("s", "shutdown")
	never := `"diagnosticsDelay":"1h"`
	const d, e = "defs/d.go", "defs/e.go"
	clean := opened(1000000, d, "go", 1, "package def\n")
	with := func(options, caps string, steps ...step) []step {
		session := viewed([]string{"defs"}, options, caps, steps...)
		session[0] = tool(typedLists(defsAll))
		return session
	}
	if part > 0 {
		fixes, text := []string{"split_lines", "join_lines", "invert_if_condition"}, resolveKinds
		switch part {
		case 2:
			fixes, text = []string{"extract_variable"}, extractKinds
		case 3:
			fixes, text = []string{"extract_variable_all"}, extractKinds
		}
		var steps []step
		for i, fix := range fixes {
			steps = append(steps, nodeAsks(1000*(i+1), text, func(id int, span string) step { return executeAt(id, e, span, fix, true) })...)
		}
		var seeds [][]step
		for len(steps) > 0 {
			n := min(len(steps), 100)
			opening := opened(1000001, e, "go", 1, text)
			seeds = append(seeds, with(never, actionCaps, append([]step{clean, opening}, append(steps[:n:n], stop)...)...))
			steps = steps[n:]
		}
		return seeds
	}
	k := func(needle string, off int) string { return placeOf(resolveKinds, needle, off) }
	x := func(needle string, off int) string { return placeOf(extractKinds, needle, off) }
	extracts := opened(1000001, e, "go", 1, extractKinds)
	extracted := with(never, actionCaps, clean, extracts,
		executeAt(1, e, x("lib.Count*2", 0)+"-"+x("lib.Count*2", 11), "extract_variable", false), applied,
		executeAt(2, e, x("lib.Count*2", 0)+"-"+x("lib.Count*2", 11), "extract_variable_all", false), applied,
		executeAt(3, e, "0:0", "extract_variable", false),
		executeAt(4, e, x("func exIfs", 0), "extract_variable_all", false),
		executeAt(5, e, x("func exIfs", 0)+"-"+x("func exIfs", 4), "extract_variable", false),
		stop)
	kinds := opened(1000001, e, "go", 1, resolveKinds)
	split := fixArgs(e, k("a int, b", 0), "split_lines", false)
	lsp := func(id any, param string) step {
		return executeWith(id, `{"command":"gopls.lsp","arguments":[`+param+`]}`)
	}
	rules := with(never, actionCaps, clean, kinds,
		executeAt(1, e, k("a int, b", 0), "split_lines", false), applied,
		executeAt(2, e, k("a int, b", 0), "split_lines", true),
		executeAt(3, e, k("fmt.Println(a, b", 0), "join_lines", false),
		executeAt(4, e, k("if a == b", 0), "invert_if_condition", false), answering(`"result":{"applied":false,"failureReason":"no room"}`),
		executeAt(5, e, k("if a == b", 0), "invert_if_condition", false), answering(`"error":{"code":5,"message":"refused"}`),
		executeAt(9, e, "99:0", "split_lines", false),
		executeAt(10, "defs/none.go", "0:0", "split_lines", false),
		executeAt(11, "defs/go.mod", "0:0", "split_lines", false),
		executeAt(12, e, "0:0", "no_such_fix", false),
		executeAt(13, e, k("len(c)", 0)+"-"+k("len(c)", 6), "extract_function", false),
		executeWith(14, `{"command":"gopls.no_such"}`),
		executeWith(15, `{"command":"gopls.apply_fix"}`),
		executeWith(16, `{"command":"gopls.apply_fix","arguments":[`+split+`,`+split+`]}`),
		executeWith(17, `{"command":"gopls.apply_fix","arguments":[{"Fix":5}]}`),
		executeWith(18, `{"command":"gopls.apply_fix","arguments":[`+split+`,{"source":"menu"}]}`), applied,
		executeWith(19, `{"command":"gopls.apply_fix","arguments":[`+split+`,{"source":""}]}`),
		executeWith(20, `{"command":"gopls.apply_fix","arguments":[`+split+`,{"Source":"menu","more":1}]}`), applied,
		executeWith(21, `{"command":"gopls.apply_fix","arguments":[{"source":"menu"}]}`),
		executeWith(22, `{"command":"gopls.apply_fix","arguments":[`+split+`],"formAnswers":[1]}`), applied,
		lsp(23, `{"method":"command/resolve","param":{"command":"gopls.apply_fix","arguments":[ {"a" : "<&>", "b": [1, 2]} , `+split+`]}}`),
		lsp(24, `{"method":"command/resolve","param":{"command":"gopls.add_test"}}`),
		lsp(25, `{"method":"command/resolve","param":{"command":5}}`),
		lsp(26, `{"method":"command/resolve"}`),
		lsp(27, `{"method":"no/such"}`),
		lsp(28, `{"method":"textDocument/hover","param":{}}`),
		lsp(29, `5`),
		executeWith(30, `{"command":"gopls.lsp","arguments":[]}`),
		call(31, "command/resolve", `{"command":"gopls.apply_fix","arguments":[`+split+`]}`),
		call(32, "command/resolve", `{"command":"gopls.modify_tags"}`),
		resolveWith(33, `"title":"T","kind":"refactor.rewrite","command":{"title":"C","tooltip":"t","command":"gopls.apply_fix","arguments":[`+split+`]}`),
		resolveWith(34, `"title":"T","command":{"title":"C","command":"gopls.apply_fix"},"data":{"title":"T","command":"gopls.apply_fix","arguments":[`+fixArgs(e, k("a int, b", 0), "split_lines", true)+`]}`),
		resolveWith(35, `"title":"T","command":{"title":"C","command":"gopls.apply_fix"},"data":{"title":"T","command":"gopls.apply_fix","arguments":[{"Fix":"no_such_fix","Location":{"uri":"x"},"ResolveEdits":true}]}`),
		stop)
	loud := `"diagnosticsDelay":"1h","verboseWorkDoneProgress":true`
	reports := `"capabilities":{"window":{"workDoneProgress":true}}`
	verbose := with(loud, `"capabilities":{}`, clean, kinds,
		executeAt(1, e, k("a int, b", 0), "split_lines", false), applied,
		executeWith(2, `{"command":"gopls.no_such"}`),
		lsp(3, `{"method":"command/resolve","param":{"command":"gopls.apply_fix"}}`),
		stop)
	reported := with(loud, reports, clean, kinds,
		executeAt(1, e, k("a int, b", 0), "split_lines", false), answering(`"result":null`), applied,
		executeAt(2, e, "0:0", "no_such_fix", false), answering(`"result":null`),
		stop)
	return [][]step{rules, extracted, verbose, reported}
}

// executedAsks are requests to run random fixes at n random places of
// the file name with the text text, numbered from id, each answered by
// an editor that applies the edits.
func executedAsks(rng *rand.Rand, id int, name, text string, n int) []step {
	var steps []step
	for i, at := range highlightSelections(rng, text, n) {
		span := fmt.Sprintf("%d:%d-%d:%d", at.Start.Line, at.Start.Character, at.End.Line, at.End.Character)
		steps = append(steps, executeAt(id+i, name, span, pick(rng, resolveFixes), rng.Intn(4) == 0), applied)
	}
	return steps
}
