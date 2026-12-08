// This file is part of rgopls, not of gopls. It is copied beside gopls's
// marker_test.go (see ../../CLAUDE.md). It runs every vendored marker test
// as upstream's Test does, and writes down each message between the test
// editor and the server.

package marker

import (
	"bytes"
	"context"
	"encoding/json"
	"fmt"
	"io"
	"net"
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"runtime"
	"slices"
	"sort"
	"strings"
	"sync"
	"testing"

	"github.com/modelcontextprotocol/go-sdk/mcp"
	"golang.org/x/tools/gopls/internal/cache"
	"golang.org/x/tools/gopls/internal/debug"
	"golang.org/x/tools/gopls/internal/lsprpc"
	internalmcp "golang.org/x/tools/gopls/internal/mcp"
	"golang.org/x/tools/gopls/internal/protocol"
	"golang.org/x/tools/gopls/internal/test/compare"
	"golang.org/x/tools/gopls/internal/test/integration"
	"golang.org/x/tools/gopls/internal/test/integration/fake"
	"golang.org/x/tools/internal/expect"
	"golang.org/x/tools/internal/jsonrpc2"
	"golang.org/x/tools/internal/jsonrpc2/servertest"
	"golang.org/x/tools/internal/testenv"
	"golang.org/x/tools/txtar"
)

// lines is the file of a transcript: one message a line, after a word
// that says who sent it, with $ROOT for the directory of the sandbox.
type lines struct {
	root string
	mu   sync.Mutex
	out  *os.File
}

func (l *lines) add(sender string, data []byte) {
	line := sender + " " + strings.ReplaceAll(string(data), l.root, "$ROOT") + "\n"
	l.mu.Lock()
	defer l.mu.Unlock()
	if _, err := l.out.WriteString(line); err != nil {
		panic(err)
	}
}

// transcript is the stream of the editor's end, which writes down what
// passes: ">" before a message of the editor, "<" before one of the
// server.
type transcript struct {
	jsonrpc2.Stream
	*lines
}

func (s *transcript) add(sender string, msg jsonrpc2.Message) {
	data, err := json.Marshal(msg)
	if err != nil {
		panic(err)
	}
	s.lines.add(sender, data)
}

// mcpTap is the handler of the MCP server, which writes down what
// passes: "mcp>" before a message that the client posts, "mcp<" before
// one that the server sends as an event.
type mcpTap struct {
	http.Handler
	*lines
}

func (m mcpTap) ServeHTTP(w http.ResponseWriter, r *http.Request) {
	if r.Method == http.MethodPost {
		body, err := io.ReadAll(r.Body)
		if err != nil {
			panic(err)
		}
		m.add("mcp>", body)
		r.Body = io.NopCloser(bytes.NewReader(body))
	} else {
		w = &eventTap{ResponseWriter: w, lines: m.lines}
	}
	m.Handler.ServeHTTP(w, r)
}

// eventTap is the answer to the request that the events of an MCP
// session come on.
type eventTap struct {
	http.ResponseWriter
	*lines
	pending []byte
}

func (w *eventTap) Unwrap() http.ResponseWriter { return w.ResponseWriter }

func (w *eventTap) Write(data []byte) (int, error) {
	w.pending = append(w.pending, data...)
	for {
		event, rest, found := bytes.Cut(w.pending, []byte("\n\n"))
		if !found {
			break
		}
		if message, ok := bytes.CutPrefix(event, []byte("event: message\ndata: ")); ok {
			w.add("mcp<", message)
		}
		w.pending = bytes.Clone(rest)
	}
	return w.ResponseWriter.Write(data)
}

func (s *transcript) Read(ctx context.Context) (jsonrpc2.Message, int64, error) {
	msg, n, err := s.Stream.Read(ctx)
	if err == nil {
		s.add("<", msg)
	}
	return msg, n, err
}

func (s *transcript) Write(ctx context.Context, msg jsonrpc2.Message) (int64, error) {
	s.add(">", msg)
	return s.Stream.Write(ctx, msg)
}

// transcriptEnv is upstream's newEnv with a transcript on the editor's
// stream.
func transcriptEnv(t testing.TB, cache *cache.Cache, test *markerTest, config fake.EditorConfig, out *os.File) *integration.Env {
	root := t.TempDir()
	if v, ok := t.(interface{ setRoot(string) }); ok {
		v.setRoot(root)
	}
	sandbox, err := fake.NewSandbox(&fake.SandboxConfig{
		RootDir:    root,
		Files:      test.files,
		ProxyFiles: test.proxyFiles,
	})
	if err != nil {
		t.Fatal(err)
	}
	for _, dir := range test.writeGoSum {
		if _, err := sandbox.RunGoCommand(context.Background(), dir, "list", []string{"-mod=mod", "./..."}, []string{"GOWORK=off"}, true); err != nil {
			t.Fatal(err)
		}
	}
	ctx := debug.WithInstance(context.Background(), "")
	awaiter := integration.NewAwaiter(sandbox.Workdir)
	ss := lsprpc.NewStreamServer(cache, false, nil)
	written := &lines{root: root, out: out}
	var mcpServer *httptest.Server
	if test.mcp {
		mcpServer = httptest.NewServer(mcpTap{internalmcp.HTTPHandler(ss, false, nil), written})
	}
	// The pipe server frames the server's end first, then the editor's.
	ends := 0
	framer := func(conn net.Conn) jsonrpc2.Stream {
		ends++
		stream := jsonrpc2.NewRawStream(conn)
		if ends == 2 {
			return &transcript{Stream: stream, lines: written}
		}
		return stream
	}
	server := servertest.NewPipeServer(ss, framer)
	editor, err := fake.NewEditor(sandbox, config).Connect(ctx, server, awaiter.Hooks())
	if err != nil {
		sandbox.Close()
		t.Fatal(err)
	}
	if err := awaiter.Await(ctx, integration.OnceMet(
		integration.InitialWorkspaceLoad,
		integration.NoShownMessage(""),
	)); err != nil {
		sandbox.Close()
		t.Fatal(err)
	}
	var mcpSession *mcp.ClientSession
	if test.mcp {
		client := mcp.NewClient(&mcp.Implementation{Name: "test", Version: "v1.0.0"}, nil)
		mcpSession, err = client.Connect(ctx, &mcp.SSEClientTransport{Endpoint: mcpServer.URL}, nil)
		if err != nil {
			t.Fatalf("fail to connect to mcp server: %v", err)
		}
	}
	return &integration.Env{
		TB:         t,
		Ctx:        ctx,
		Editor:     editor,
		Sandbox:    sandbox,
		Awaiter:    awaiter,
		MCPSession: mcpSession,
		MCPServer:  mcpServer,
	}
}

// transcriptSkip skips the test where upstream's Test skips it, in
// upstream's words.
func transcriptSkip(t testing.TB, test *markerTest) {
	if test.skipReason != "" {
		t.Skip(test.skipReason)
	}
	if slices.Contains(test.skipGOOS, runtime.GOOS) {
		t.Skipf("skipping on %s due to -skip_goos", runtime.GOOS)
	}
	if slices.Contains(test.skipGOARCH, runtime.GOARCH) {
		t.Skipf("skipping on %s due to -skip_goarch", runtime.GOARCH)
	}
	version := func(flag, text string) int {
		var go1point int
		if _, err := fmt.Sscanf(text, "go1.%d", &go1point); err != nil {
			t.Fatalf("parsing -%s version: %v", flag, err)
		}
		return go1point
	}
	if test.minGoVersion != "" {
		testenv.NeedsGo1Point(t, version("min_go", test.minGoVersion))
	}
	if test.maxGoVersion != "" {
		testenv.SkipAfterGo1Point(t, version("max_go", test.maxGoVersion))
	}
	if test.minGoCommandVersion != "" {
		testenv.NeedsGoCommand1Point(t, version("min_go_command", test.minGoCommandVersion))
	}
	if test.maxGoCommandVersion != "" {
		testenv.SkipAfterGoCommand1Point(t, version("max_go_command", test.maxGoCommandVersion))
	}
	if test.cgo {
		if os.Getenv("CGO_ENABLED") == "0" {
			t.Skip("skipping due to CGO_ENABLED=0")
		}
		testenv.NeedsTool(t, "cgo")
	}
}

// transcriptRun is the body of upstream's Test for one test.
func transcriptRun(t testing.TB, cache *cache.Cache, test *markerTest, out *os.File) {
	config := fake.EditorConfig{
		Settings:         test.settings,
		CapabilitiesJSON: test.capabilities,
		Env:              test.env,
	}
	if _, ok := config.Settings["diagnosticsDelay"]; !ok {
		if config.Settings == nil {
			config.Settings = make(map[string]any)
		}
		config.Settings["diagnosticsDelay"] = "10ms"
	}
	run := &markerTestRun{
		test:       test,
		env:        transcriptEnv(t, cache, test, config, out),
		settings:   config.Settings,
		values:     make(map[expect.Identifier]any),
		diags:      make(map[protocol.Location][]protocol.Diagnostic),
		extraNotes: make(map[protocol.DocumentURI]map[string][]*expect.Note),
	}
	defer run.env.Close()
	run.values["BUILTIN"] = protocol.Location{URI: "file:///pseudo/builtin/builtin.go"}
	run.values["UNSAFE"] = protocol.Location{URI: "file:///pseudo/unsafe/unsafe.go"}

	// Upstream opens the files in the order of a map. Here the order is
	// that of the names, so that two runs send the same.
	var names []string
	for name := range test.files {
		names = append(names, name)
	}
	sort.Strings(names)
	for _, name := range names {
		run.env.OpenFile(name)
	}
	allDiags := make(map[string][]protocol.Diagnostic)
	if run.env.Editor.ServerCapabilities().DiagnosticProvider != nil {
		for _, name := range names {
			if strings.HasSuffix(name, ".go") {
				allDiags[name] = run.env.Diagnostics(name)
			}
		}
	} else {
		run.env.AfterChange()
		var diags map[string]*protocol.PublishDiagnosticsParams
		run.env.AfterChange(integration.ReadAllDiagnostics(&diags))
		for path, params := range diags {
			allDiags[path] = params.Diagnostics
		}
	}
	for path, diags := range allDiags {
		uri := run.env.Sandbox.Workdir.URI(path)
		for _, diag := range diags {
			loc := protocol.Location{
				URI:   uri,
				Range: protocol.Range{Start: diag.Range.Start, End: diag.Range.Start},
			}
			run.diags[loc] = append(run.diags[loc], diag)
		}
	}
	var markers []marker
	for _, note := range test.notes {
		mark := marker{run: run, note: note}
		if fn, ok := valueMarkerFuncs[note.Name]; ok {
			fn(mark)
		} else if _, ok := actionMarkerFuncs[note.Name]; ok {
			markers = append(markers, mark)
		} else {
			uri := mark.uri()
			if run.extraNotes[uri] == nil {
				run.extraNotes[uri] = make(map[string][]*expect.Note)
			}
			run.extraNotes[uri][note.Name] = append(run.extraNotes[uri][note.Name], note)
		}
	}
	for _, mark := range markers {
		actionMarkerFuncs[mark.note.Name](mark)
	}
	if !test.ignoreExtraDiags {
		for loc, diags := range run.diags {
			for _, diag := range diags {
				exactLoc := protocol.Location{URI: loc.URI, Range: diag.Range}
				t.Errorf("%s: unexpected diagnostic: %q", run.fmtLoc(exactLoc), diag.MessageString())
			}
		}
	}
	for uri, extras := range run.extraNotes {
		for name, extra := range extras {
			if len(extra) > 0 {
				t.Errorf("%s: %d unused %q markers", run.env.Sandbox.Workdir.URIToPath(uri), len(extra), name)
			}
		}
	}
	if !test.errorsOK {
		run.env.AfterChange(integration.NoErrorLogs())
	}
	formatted, err := formatTest(test)
	if err != nil {
		t.Errorf("formatTest: %v", err)
	} else if !t.Failed() {
		if diff := compare.NamedText("formatted", "on-disk", string(formatted), string(test.content)); diff != "" {
			transcriptDifferences(t, test.content, formatted)
		}
	}
}

// transcriptDifferences is upstream's checkDifferences for any testing.TB.
func transcriptDifferences(t testing.TB, result, disk []byte) {
	got := txtar.Parse(result)
	want := txtar.Parse(disk)
	for i, tf := range got.Files {
		if i >= len(want.Files) {
			t.Errorf("test failed to create file %s", tf.Name)
			continue
		}
		ff := want.Files[i]
		if strings.HasPrefix(tf.Name, "@") && strings.HasPrefix(ff.Name, "@") && tf.Name == ff.Name &&
			bytes.HasPrefix(tf.Data, []byte("@@")) && bytes.HasPrefix(ff.Data, []byte("@@")) {
			continue
		}
		if !bytes.Equal(tf.Data, ff.Data) {
			t.Errorf("%s differs, got:%q want:%q", tf.Name, tf.Data, ff.Data)
		}
	}
}

// TestRgoplsDumpTranscripts writes, into the directory that
// RGOPLS_TRANSCRIPT_DIR names, one file of messages for each marker test
// and results.tsv, which says how each test ended.
func TestRgoplsDumpTranscripts(t *testing.T) {
	dir := os.Getenv("RGOPLS_TRANSCRIPT_DIR")
	if dir == "" {
		t.Skip("RGOPLS_TRANSCRIPT_DIR is not set")
	}
	testenv.NeedsGoPackages(t)
	tests, err := loadMarkerTests("testdata")
	if err != nil {
		t.Fatal(err)
	}
	var (
		mu      sync.Mutex
		results []string
	)
	cache := cache.New(nil)
	t.Run("tests", func(t *testing.T) {
		for _, test := range tests {
			t.Run(test.name, func(t *testing.T) {
				t.Parallel()
				result := "pass"
				defer func() {
					if t.Failed() {
						result = "fail"
					} else if t.Skipped() {
						result = "skip"
					}
					mu.Lock()
					defer mu.Unlock()
					results = append(results, test.name+"\t"+result+"\n")
				}()
				transcriptSkip(t, test)
				name := strings.ReplaceAll(strings.TrimSuffix(test.name, ".txt"), "/", "__")
				out, err := os.Create(filepath.Join(dir, name+".jsonl"))
				if err != nil {
					t.Fatal(err)
				}
				defer out.Close()
				transcriptRun(t, cache, test, out)
			})
		}
	})
	sort.Strings(results)
	if err := os.WriteFile(filepath.Join(dir, "results.tsv"), []byte(strings.Join(results, "")), 0o644); err != nil {
		t.Fatal(err)
	}
}

// verdict is a testing.TB that writes down how a test ends and does not
// end the Go test with it.
type verdict struct {
	testing.TB
	mu       sync.Mutex
	root     string
	result   string
	messages []string
}

// setRoot tells the verdict the directory of the sandbox, which it
// writes as $ROOT.
func (v *verdict) setRoot(root string) {
	v.mu.Lock()
	defer v.mu.Unlock()
	v.root = root
}

func (v *verdict) end(result, message string) {
	v.mu.Lock()
	defer v.mu.Unlock()
	if v.result != "fail" {
		v.result = result
	}
	if message != "" {
		if v.root != "" {
			message = strings.ReplaceAll(message, v.root, "$ROOT")
		}
		v.messages = append(v.messages, message)
	}
}

func (v *verdict) Error(args ...any)                 { v.end("fail", fmt.Sprint(args...)) }
func (v *verdict) Errorf(format string, args ...any) { v.end("fail", fmt.Sprintf(format, args...)) }
func (v *verdict) Fail()                             { v.end("fail", "") }
func (v *verdict) FailNow()                          { v.end("fail", ""); runtime.Goexit() }
func (v *verdict) Fatal(args ...any)                 { v.end("fail", fmt.Sprint(args...)); runtime.Goexit() }
func (v *verdict) Fatalf(format string, args ...any) {
	v.end("fail", fmt.Sprintf(format, args...))
	runtime.Goexit()
}
func (v *verdict) Skip(args ...any) { v.end("skip", fmt.Sprint(args...)); runtime.Goexit() }
func (v *verdict) Skipf(format string, args ...any) {
	v.end("skip", fmt.Sprintf(format, args...))
	runtime.Goexit()
}
func (v *verdict) SkipNow() { v.end("skip", ""); runtime.Goexit() }
func (v *verdict) Failed() bool {
	v.mu.Lock()
	defer v.mu.Unlock()
	return v.result == "fail"
}

// TestRgoplsDumpCases runs the tests of the runner itself, which are in
// the directory that RGOPLS_CASES_DIR names. For each archive there it
// writes the messages beside it. variants.jsonl there lists changes to the
// archives: a line is a JSON object with the name of an archive, the name
// of the variant, and pairs of old and new text. For each variant it
// writes to verdicts.jsonl how upstream's runner ends, and what it reports.
func TestRgoplsDumpCases(t *testing.T) {
	dir := os.Getenv("RGOPLS_CASES_DIR")
	if dir == "" {
		t.Skip("RGOPLS_CASES_DIR is not set")
	}
	cache := cache.New(nil)
	run := func(name string, content []byte, out *os.File) *verdict {
		v := &verdict{TB: t, result: "pass"}
		done := make(chan struct{})
		go func() {
			defer close(done)
			test, err := loadMarkerTest(name, content)
			if err != nil {
				v.Fatalf("load: %v", err)
			}
			transcriptSkip(v, test)
			transcriptRun(v, cache, test, out)
		}()
		<-done
		return v
	}
	variants, err := os.ReadFile(filepath.Join(dir, "variants.jsonl"))
	if err != nil {
		t.Fatal(err)
	}
	var verdicts bytes.Buffer
	for _, line := range strings.Split(strings.TrimSpace(string(variants)), "\n") {
		var variant struct {
			Base  string   `json:"base"`
			Name  string   `json:"name"`
			Edits []string `json:"edits"`
		}
		if err := json.Unmarshal([]byte(line), &variant); err != nil {
			t.Fatal(err)
		}
		content, err := os.ReadFile(filepath.Join(dir, variant.Base))
		if err != nil {
			t.Fatal(err)
		}
		text := string(content)
		for i := 0; i+1 < len(variant.Edits); i += 2 {
			if strings.Count(text, variant.Edits[i]) != 1 {
				t.Fatalf("%s %s: %q must come once", variant.Base, variant.Name, variant.Edits[i])
			}
			text = strings.Replace(text, variant.Edits[i], variant.Edits[i+1], 1)
		}
		junk, err := os.CreateTemp(t.TempDir(), "transcript")
		if err != nil {
			t.Fatal(err)
		}
		v := run(variant.Base, []byte(text), junk)
		junk.Close()
		messages := v.messages
		if messages == nil {
			messages = []string{}
		}
		record, err := json.Marshal(map[string]any{
			"base": variant.Base, "name": variant.Name, "verdict": v.result, "messages": messages,
		})
		if err != nil {
			t.Fatal(err)
		}
		verdicts.Write(record)
		verdicts.WriteByte('\n')
	}
	if err := os.WriteFile(filepath.Join(dir, "verdicts.jsonl"), verdicts.Bytes(), 0o644); err != nil {
		t.Fatal(err)
	}
	archives, err := filepath.Glob(filepath.Join(dir, "*.txt"))
	if err != nil {
		t.Fatal(err)
	}
	for _, archive := range archives {
		content, err := os.ReadFile(archive)
		if err != nil {
			t.Fatal(err)
		}
		out, err := os.Create(strings.TrimSuffix(archive, ".txt") + ".jsonl")
		if err != nil {
			t.Fatal(err)
		}
		v := run(filepath.Base(archive), content, out)
		out.Close()
		if v.result != "pass" {
			t.Errorf("%s: %s: %s", archive, v.result, strings.Join(v.messages, "\n"))
		}
	}
}
