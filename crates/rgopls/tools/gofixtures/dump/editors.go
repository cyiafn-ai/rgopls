package main

import (
	"math/rand"
	"strings"
)

// editors are parameters of initialize from editors that announce
// different things. What an editor announces decides three parts of
// gopls's answer (codeActionProvider, renameProvider and
// semanticTokensProvider) and what gopls registers for on initialized.
// None names a folder: the sessions of documents.go do.
var editors = []string{
	`{"capabilities":{"workspace":{"configuration":true}}}`,
	`{"capabilities":{"workspace":{"configuration":true,"didChangeConfiguration":{"dynamicRegistration":true}}}}`,
	`{"capabilities":{"workspace":{"didChangeConfiguration":{"dynamicRegistration":true}}}}`,
	`{"capabilities":{"workspace":{"didChangeWatchedFiles":{"dynamicRegistration":true}}}}`,
	`{"capabilities":{"workspace":{"didChangeWatchedFiles":{"dynamicRegistration":true,"relativePatternSupport":true},"configuration":true,"didChangeConfiguration":{"dynamicRegistration":true}}}}`,
	`{"capabilities":{"workspace":{"configuration":false,"didChangeConfiguration":{"dynamicRegistration":false},"didChangeWatchedFiles":{}}}}`,
	`{"capabilities":{"textDocument":{"rename":{"prepareSupport":true}}}}`,
	`{"capabilities":{"textDocument":{"rename":{"prepareSupport":false,"dynamicRegistration":true}}}}`,
	`{"capabilities":{"textDocument":{"rename":{}}}}`,
	`{"capabilities":{"textDocument":{"rename":null}}}`,
	`{"capabilities":{"textDocument":{"codeAction":{"codeActionLiteralSupport":{"codeActionKind":{"valueSet":["quickfix"]}}}}}}`,
	`{"capabilities":{"textDocument":{"codeAction":{"codeActionLiteralSupport":{"codeActionKind":{"valueSet":[""]}}}}}}`,
	`{"capabilities":{"textDocument":{"codeAction":{"codeActionLiteralSupport":{"codeActionKind":{"valueSet":[]}}}}}}`,
	`{"capabilities":{"textDocument":{"codeAction":{"codeActionLiteralSupport":{"codeActionKind":{"valueSet":null}}}}}}`,
	`{"capabilities":{"textDocument":{"codeAction":{"codeActionLiteralSupport":{},"dataSupport":true,"resolveSupport":{"properties":["edit"]}}}}}`,
	`{"capabilities":{"textDocument":{"semanticTokens":{"dynamicRegistration":true,"tokenTypes":["type"],"tokenModifiers":[],"formats":["relative"],"requests":{"full":true}}}}}`,
	// Names in any case, and a member that comes twice: Go reads the
	// second into what the first left.
	`{"Capabilities":{"WORKSPACE":{"Configuration":true},"TextDocument":{"RENAME":{"PREPARESUPPORT":true}}}}`,
	`{"capabilities":{"workspace":{"configuration":true}},"capabilities":{"workspace":{"configuration":false}}}`,
	`{"capabilities":{"workspace":{"configuration":true}},"capabilities":{"workspace":{}}}`,
	`{"capabilities":{"textDocument":{"rename":{"prepareSupport":true}}},"capabilities":{"textDocument":{"rename":null}}}`,
	`{"capabilities":{"textDocument":{"rename":{"prepareSupport":true}}},"capabilities":{"textDocument":{"rename":{}}}}`,
	`{"capabilities":{"textDocument":{"codeAction":{"codeActionLiteralSupport":{"codeActionKind":{"valueSet":["a"]}}}}},"capabilities":{"textDocument":{"codeAction":{"codeActionLiteralSupport":{"codeActionKind":{"valueSet":[]}}}}}}`,
	// An editor that announces all of it, and much that changes nothing
	// in a session without a folder.
	`{"processId":7,"clientInfo":{"name":"ed","version":"1"},"locale":"en","rootUri":null,"trace":"off","workspaceFolders":null,` +
		`"capabilities":{"workspace":{"applyEdit":true,"workspaceEdit":{"documentChanges":true,"resourceOperations":["create","rename","delete"]},` +
		`"configuration":true,"didChangeConfiguration":{"dynamicRegistration":true},"didChangeWatchedFiles":{"dynamicRegistration":true,"relativePatternSupport":true},"workspaceFolders":true},` +
		`"textDocument":{"completion":{"completionItem":{"snippetSupport":true,"insertReplaceSupport":true,"labelDetailsSupport":true,"tagSupport":{"valueSet":[1]}}},` +
		`"hover":{"contentFormat":["markdown","plaintext"]},"foldingRange":{"lineFoldingOnly":true},"documentSymbol":{"hierarchicalDocumentSymbolSupport":true},` +
		`"publishDiagnostics":{"relatedInformation":true},"rename":{"prepareSupport":true,"prepareSupportDefaultBehavior":1},` +
		`"codeAction":{"codeActionLiteralSupport":{"codeActionKind":{"valueSet":["","quickfix","refactor","source"]}},"dataSupport":true,"resolveSupport":{"properties":["edit"]}},` +
		`"semanticTokens":{"dynamicRegistration":true,"tokenTypes":["namespace","type"],"tokenModifiers":["definition"],"formats":["relative"]}},` +
		`"window":{"workDoneProgress":true,"showDocument":{"support":true},"showMessage":{"messageActionItem":{"additionalPropertiesSupport":true}}},` +
		`"general":{"positionEncodings":["utf-16"]},"experimental":{"progressMessageStyles":["log"],"interactiveResolve":{"inputTypes":["string",5]}}}}`,
}

// editorSeeds are sessions that each start with one of the editors. The
// two answers are for what gopls registers on initialized, and are
// answers to nothing when it registers less.
func editorSeeds() [][]step {
	var seeds [][]step
	for _, params := range editors {
		seeds = append(seeds, []step{
			call("i", "initialize", params), initialized, result(1, "null"), result(2, "null"), call("s", "shutdown"),
		})
	}
	watching, asking, both := editors[3], editors[1], editors[4]
	return append(seeds,
		// The editor refuses what gopls registers.
		[]step{call("i", "initialize", watching), call(5, "initialized", "{}"), refusal(1, -32601, "no watching"), call("s", "shutdown")},
		[]step{call("i", "initialize", asking), call(5, "initialized", "{}"), refusal(1, 7, "no settings"), call("s", "shutdown")},
		[]step{call("i", "initialize", both), call(5, "initialized", "{}"), result(1, "null"), refusal(2, 7, "no"), call("s", "shutdown")},
		[]step{call("i", "initialize", both), call(5, "initialized", "{}"), refusal(1, 0, "x"), result(2, "5"), call("s", "shutdown"), exit},
		// A second initialize changes nothing, and neither does one
		// that was refused for its parameters.
		[]step{call("i", "initialize", "{}"), call(2, "initialize", both), initialized, call("s", "shutdown")},
		[]step{call("i", "initialize", `{"capabilities":{"workspace":{"configuration":1}}}`), call(2, "initialize", asking), initialized, result(1, "null"), call("s", "shutdown")},
		// Before initialize gopls takes the editor for one that can do
		// everything, and it refuses an initialize after initialized.
		[]step{initialized, result(1, "null"), result(2, "null"), call("i", "initialize", watching), call(5, "initialized", "{}"), call("s", "shutdown")},
	)
}

// randomEditor is the parameters of an initialize with capabilities
// chosen at random among those that change what gopls does, and in one
// of two with settings, half of which ask to hear of all work. One in
// four names the directory of the session as its folder.
func randomEditor(rng *rand.Rand) string {
	pick := func(from ...string) string { return from[rng.Intn(len(from))] }
	join := func(parts ...string) string {
		var kept []string
		for _, part := range parts {
			if part != "" {
				kept = append(kept, part)
			}
		}
		return strings.Join(kept, ",")
	}
	workspace := join(
		pick("", "", `"configuration":true`, `"configuration":true`, `"configuration":false`),
		pick("", `"didChangeConfiguration":{"dynamicRegistration":true}`, `"didChangeConfiguration":{"dynamicRegistration":true}`, `"didChangeConfiguration":{}`),
		pick("", "", `"didChangeWatchedFiles":{"dynamicRegistration":true}`, `"didChangeWatchedFiles":{"dynamicRegistration":true,"relativePatternSupport":true}`, `"didChangeWatchedFiles":{"relativePatternSupport":true}`),
	)
	document := join(
		pick("", "", `"rename":{"prepareSupport":true}`, `"rename":{"prepareSupport":true}`, `"rename":{}`, `"rename":null`),
		pick("", "", `"codeAction":{"codeActionLiteralSupport":{"codeActionKind":{"valueSet":["quickfix","refactor"]}}}`, `"codeAction":{"codeActionLiteralSupport":{"codeActionKind":{"valueSet":[]}}}`, `"codeAction":{}`),
		pick("", "", `"semanticTokens":{"dynamicRegistration":true}`),
	)
	capabilities := join(
		pick("", `"workspace":{`+workspace+`}`, `"workspace":{`+workspace+`}`, `"workspace":{`+workspace+`}`),
		pick("", `"textDocument":{`+document+`}`, `"textDocument":{`+document+`}`),
		pick("", "", `"window":{"workDoneProgress":true}`),
	)
	options := pick("", "", `"initializationOptions":`+wishes[rng.Intn(len(wishes))], `"initializationOptions":{"verboseWorkDoneProgress":true}`)
	folder := pick("", "", "", "", "", "", `"rootUri":"file://`+place+`"`, `"workspaceFolders":[{"uri":"file://`+place+`","name":"w"},{"uri":"file://`+place+`","name":"w"}]`)
	return "{" + join(pick("", `"processId":1`, `"clientInfo":{"name":"x"}`), options, folder, `"capabilities":{`+capabilities+`}`) + "}"
}
