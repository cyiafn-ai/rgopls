// This file is part of rgopls, not of gopls. It is copied into gopls's
// internal/test/integration/fake (see ../../CLAUDE.md) and records what
// upstream's test editor sends to a server, and what it answers when the
// server asks.

package fake_test

import (
	"bufio"
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"sync"
	"testing"
	"time"

	"golang.org/x/tools/gopls/internal/test/integration"
	"golang.org/x/tools/gopls/internal/test/integration/fake"
	"golang.org/x/tools/internal/jsonrpc2"
	"golang.org/x/tools/internal/jsonrpc2/servertest"
	"golang.org/x/tools/txtar"
)

// editorFiles are the files of every case. Their names cover each
// language the editor knows and one it does not.
const editorFiles = "-- go.mod --\nmodule example.com/a\n\ngo 1.18\n" +
	"-- a.go --\npackage a\r\n\r\nvar s = \"caf\xc3\xa9 \xf0\x9f\x98\x80\"\n" +
	"-- sub/b_test.go --\npackage sub\n" +
	"-- go.work --\ngo 1.18\n\nuse .\n" +
	"-- go.sum --\n" +
	"-- go.work.sum --\n" +
	"-- t/x.tmpl --\n{{.}}\n" +
	"-- t/x.gotmpl --\n{{.}}\n" +
	"-- asm/a.s --\nTEXT x(SB),0,$0\n" +
	"-- README --\nhello\n"

// oneFile is the files of a case that is about its configuration.
const oneFile = "-- a.go --\npackage a\n"

// editorConfigs are the configuration files of the cases. The first two
// cases have editorFiles and the questions of the server, the rest
// oneFile. The capabilities are the ones the vendored marker tests have,
// and a few more that show how they are laid over the defaults.
var editorConfigs = []string{
	"",
	"-- settings.json --\n{\"hoverKind\": \"SynopsisDocumentation\", \"analyses\": {\"unusedparams\": false}, \"diagnosticsDelay\": \"1ms\"}\n" +
		"-- env --\nGOFLAGS=-mod=mod GOPATH=$SANDBOX_WORKDIR/gopath GOWORK=off\n",
	"-- settings.json --\n{\"completionBudget\": \"1s\", \"verboseWorkDoneProgress\": false}\n",
	"-- capabilities.json --\n{\"textDocument\":{\"codeAction\":{\"dataSupport\":false,\"resolveSupport\":{}}}}\n",
	"-- capabilities.json --\n{\"experimental\":{\"interactiveResolve\":{\"inputTypes\":[\"string\"]}}}\n",
	"-- capabilities.json --\n{\"configuration\":false}\n",
	"-- capabilities.json --\n{\"textDocument\":{\"semanticTokens\":{\"tokenModifiers\":[\"format\"]}}}\n",
	"-- capabilities.json --\n{\"textDocument\":{\"semanticTokens\":{\"tokenModifiers\":[\"definition\",\"number\",\"pointer\",\"readonly\",\"shadowing\",\"signature\",\"struct\"]}}}\n",
	"-- capabilities.json --\n{\"experimental\":{\"interactiveResolve\":{\"inputTypes\":[\"string\",\"bool\",\"number\",\"enum\"]}}}\n",
	"-- capabilities.json --\n{\"textDocument\":{\"codeAction\":{\"dataSupport\":true,\"resolveSupport\":{\"properties\":[\"edit\"]}}}}\n",
	"-- capabilities.json --\n{\"experimental\":{\"interactiveResolve\":{\"inputTypes\":[\"enum\"]}}}\n",
	"-- capabilities.json --\n{\"experimental\":{\"interactiveInputTypes\":[\"string\",\"bool\",\"number\",\"enum\"]}}\n",
	"-- capabilities.json --\n{\"textDocument\":{\"foldingRange\":{\"lineFoldingOnly\":true}}}\n",
	"-- capabilities.json --\n{\"textDocument\":{\"foldingRange\":{\"rangeLimit\":5000,\"lineFoldingOnly\":true}}}\n",
	"-- capabilities.json --\n{\"workspace\":{\"configuration\":false,\"workspaceEdit\":{\"documentChanges\":true}},\"window\":{\"workDoneProgress\":false,\"showDocument\":null},\"general\":{\"positionEncodings\":[\"utf-8\"]}}\n",
	"-- capabilities.json --\n{\"textDocument\":{\"completion\":{\"completionItem\":{\"snippetSupport\":false,\"tagSupport\":null,\"documentationFormat\":[\"markdown\"]}},\"hover\":{\"contentFormat\":[\"markdown\",\"plaintext\"]},\"semanticTokens\":{\"requests\":{\"full\":{\"delta\":true},\"range\":true},\"tokenTypes\":[]}}}\n",
}

// serverCalls are what the server asks the editor, in order. $WORK is the
// URI of the working directory.
var serverCalls = []struct{ method, params string }{
	{"workspace/configuration", `{"items":[{"section":"gopls"},{"section":"other"},{"scopeUri":"$WORK","section":"gopls"},{}]}`},
	{"workspace/configuration", `{"items":[]}`},
	{"workspace/configuration", `{"items":[{"scopeUri":"","section":"gopls"}]}`},
	{"client/registerCapability", `{"registrations":[{"id":"1","method":"workspace/didChangeWatchedFiles","registerOptions":{"watchers":[{"globPattern":"**/*.go"}]}}]}`},
	{"client/unregisterCapability", `{"unregisterations":[{"id":"1","method":"workspace/didChangeWatchedFiles"}]}`},
	{"window/workDoneProgress/create", `{"token":"t1"}`},
	{"window/showDocument", `{"uri":"$WORK/a.go","takeFocus":true}`},
	{"window/showMessageRequest", `{"type":1,"message":"choose","actions":[{"title":"yes"}]}`},
	{"workspace/workspaceFolders", `null`},
	{"workspace/applyEdit", `{"edit":{"documentChanges":[]}}`},
	{"workspace/applyEdit", `{"edit":{"changes":{}}}`},
	{"workspace/applyEdit", `{"edit":{"changes":{"$WORK/a.go":[{"range":{"start":{"line":0,"character":0},"end":{"line":0,"character":0}},"newText":"x"}]}}}`},
	{"workspace/codeLens/refresh", `null`},
	{"workspace/inlayHint/refresh", `null`},
	{"workspace/diagnostic/refresh", `null`},
	{"workspace/foldingRange/refresh", `null`},
	{"workspace/inlineValue/refresh", `null`},
	{"workspace/semanticTokens/refresh", `null`},
	{"workspace/textDocumentContent/refresh", `{"uri":"$WORK/a.go"}`},
	{"rgopls/unknown", `{}`},
}

// canonical writes JSON with the keys of every object in order, and
// $ROOT for the directory of the sandbox.
func canonical(t *testing.T, root string, raw []byte) string {
	if len(raw) == 0 {
		return "null"
	}
	var value any
	if err := json.Unmarshal(raw, &value); err != nil {
		t.Fatalf("%v: %s", err, raw)
	}
	var out bytes.Buffer
	encoder := json.NewEncoder(&out)
	encoder.SetEscapeHTML(false)
	if err := encoder.Encode(value); err != nil {
		t.Fatal(err)
	}
	return strings.ReplaceAll(strings.TrimSuffix(out.String(), "\n"), root, "$ROOT")
}

// recorder is a server that writes down what the editor sends.
type recorder struct {
	t     *testing.T
	root  string
	mu    sync.Mutex
	lines []string
	conn  chan jsonrpc2.Conn
}

func (r *recorder) add(format string, args ...any) {
	r.mu.Lock()
	defer r.mu.Unlock()
	r.lines = append(r.lines, fmt.Sprintf(format, args...))
}

func (r *recorder) count() int {
	r.mu.Lock()
	defer r.mu.Unlock()
	return len(r.lines)
}

func (r *recorder) ServeStream(ctx context.Context, conn jsonrpc2.Conn) error {
	conn.Go(ctx, func(ctx context.Context, reply jsonrpc2.Replier, req jsonrpc2.Request) error {
		_, isCall := req.(*jsonrpc2.Call)
		kind := "notify"
		if isCall {
			kind = "call"
		}
		r.add("%s %s %s", kind, req.Method(), canonical(r.t, r.root, req.Params()))
		switch {
		case req.Method() == "initialize":
			return reply(ctx, map[string]any{"capabilities": map[string]any{"hoverProvider": true}}, nil)
		case isCall:
			return reply(ctx, nil, nil)
		case req.Method() == "exit":
			// The editor waits for the server to hang up.
			return conn.Close()
		}
		return nil
	})
	r.conn <- conn
	<-conn.Done()
	return conn.Err()
}

// TestRgoplsDumpEditor writes editor.tsv into the directory that
// RGOPLS_DUMP_DIR names.
func TestRgoplsDumpEditor(t *testing.T) {
	dir := os.Getenv("RGOPLS_DUMP_DIR")
	if dir == "" {
		t.Skip("RGOPLS_DUMP_DIR is not set")
	}
	file, err := os.Create(filepath.Join(dir, "editor.tsv"))
	if err != nil {
		t.Fatal(err)
	}
	out := bufio.NewWriter(file)
	ctx := context.Background()
	for i, configuration := range editorConfigs {
		// The comment of an archive says that the server asks its questions.
		whole := i < 2
		content := oneFile + configuration
		if whole {
			content = "ask\n" + editorFiles + configuration
		}
		// The configuration of a marker test, as upstream's runner reads it.
		var config fake.EditorConfig
		files := make(map[string][]byte)
		var names []string
		for _, file := range txtar.Parse([]byte(content)).Files {
			switch file.Name {
			case "settings.json":
				if err := json.Unmarshal(file.Data, &config.Settings); err != nil {
					t.Fatal(err)
				}
			case "capabilities.json":
				config.CapabilitiesJSON = file.Data
			case "env":
				config.Env = make(map[string]string)
				for _, field := range strings.Fields(string(file.Data)) {
					key, value, _ := strings.Cut(field, "=")
					config.Env[key] = value
				}
			default:
				files[file.Name] = file.Data
				names = append(names, file.Name)
			}
		}
		root := t.TempDir()
		sandbox, err := fake.NewSandbox(&fake.SandboxConfig{RootDir: root, Files: files})
		if err != nil {
			t.Fatal(err)
		}
		server := &recorder{t: t, root: root, conn: make(chan jsonrpc2.Conn, 1)}
		awaiter := integration.NewAwaiter(sandbox.Workdir)
		connector := servertest.NewPipeServer(server, jsonrpc2.NewRawStream)
		editor, err := fake.NewEditor(sandbox, config).Connect(ctx, connector, awaiter.Hooks())
		if err != nil {
			t.Fatal(err)
		}
		conn := <-server.conn
		for _, name := range names {
			if err := editor.OpenFile(ctx, name); err != nil {
				t.Fatal(err)
			}
		}
		// Opening a file again sends nothing.
		if err := editor.OpenFile(ctx, names[0]); err != nil {
			t.Fatal(err)
		}
		// The server takes a notification in some time after the editor
		// has sent it. Its questions come after all of them.
		for server.count() < len(names)+2 {
			time.Sleep(time.Millisecond)
		}
		work := string(sandbox.Workdir.RootURI())
		for _, call := range serverCalls {
			if !whole {
				break
			}
			params := json.RawMessage(strings.ReplaceAll(call.params, "$WORK", work))
			server.add("ask %s %s", call.method, canonical(t, root, params))
			var result json.RawMessage
			_, err := conn.Call(ctx, call.method, params, &result)
			var wire *jsonrpc2.WireError
			switch {
			case errors.As(err, &wire):
				server.add("error %d %s", wire.Code, wire.Message)
			case err != nil:
				t.Fatal(err)
			default:
				server.add("answer %s", canonical(t, root, result))
			}
		}
		if err := editor.Close(ctx); err != nil {
			t.Fatal(err)
		}
		fmt.Fprintf(out, "%s\t%s\n", strconv.Quote(content), strconv.Quote(strings.Join(server.lines, "\n")))
		if err := sandbox.Close(); err != nil {
			t.Fatal(err)
		}
	}
	if err := out.Flush(); err != nil {
		t.Fatal(err)
	}
	if err := file.Close(); err != nil {
		t.Fatal(err)
	}
}
