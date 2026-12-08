// This file is part of rgopls, not of gopls. It is copied beside gopls's
// internal/mcp package (see ../../CLAUDE.md), which is one that may
// import the MCP SDK. It runs the SDK's client, as gopls's marker tests
// set it up, against a server that answers from a script, and writes down
// what the client sends and how each step ends for it.

package mcp

import (
	"bytes"
	"context"
	"encoding/json"
	"fmt"
	"io"
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"strings"
	"sync"
	"testing"
	"time"

	sdk "github.com/modelcontextprotocol/go-sdk/mcp"
)

// A step is what the server does with one message that the client posts.
type step struct {
	// Reply holds the data of the message events to send. $ID stands for
	// the id of the posted message.
	Reply []string `json:"reply,omitempty"`
	// Status is the status of the answer to the POST, 202 when zero.
	Status int `json:"status,omitempty"`
	// Close ends the stream of events after the replies.
	Close bool `json:"close,omitempty"`
}

// A call is one tool call the client makes once it is connected.
type call struct {
	Tool string `json:"tool"`
	// Arguments is a JSON object, or empty for no arguments.
	Arguments string `json:"arguments,omitempty"`
}

type scenario struct {
	Name string `json:"name"`
	// Get is the status of the answer to the GET, 200 when zero.
	Get int `json:"get,omitempty"`
	// First is the name of the first event, "endpoint" when empty.
	First string `json:"first,omitempty"`
	// Silent ends the stream of events before its first event.
	Silent bool `json:"silent,omitempty"`
	Steps []step `json:"steps"`
	Calls []call `json:"calls"`
	// Sent is what the client posted, in order.
	Sent []string `json:"sent"`
	// Outcomes says how connecting ended, then each call.
	Outcomes []string `json:"outcomes"`
}

// scripted is the server of one scenario.
type scripted struct {
	scenario *scenario
	mu       sync.Mutex
	next     int
	events   chan string
	closed   chan struct{}
}

func (s *scripted) ServeHTTP(w http.ResponseWriter, r *http.Request) {
	if r.Method == http.MethodGet {
		if s.scenario.Get != 0 {
			http.Error(w, "no", s.scenario.Get)
			return
		}
		w.Header().Set("Content-Type", "text/event-stream")
		if s.scenario.Silent {
			return
		}
		first := s.scenario.First
		if first == "" {
			first = "endpoint"
		}
		fmt.Fprintf(w, "event: %s\ndata: /?sessionid=one\n\n", first)
		w.(http.Flusher).Flush()
		for {
			select {
			case data := <-s.events:
				fmt.Fprintf(w, "event: message\ndata: %s\n\n", data)
				w.(http.Flusher).Flush()
			case <-s.closed:
				return
			case <-r.Context().Done():
				return
			}
		}
	}
	body, err := io.ReadAll(r.Body)
	if err != nil {
		panic(err)
	}
	s.mu.Lock()
	defer s.mu.Unlock()
	s.scenario.Sent = append(s.scenario.Sent, string(body))
	if s.next >= len(s.scenario.Steps) {
		w.WriteHeader(http.StatusAccepted)
		return
	}
	step := s.scenario.Steps[s.next]
	s.next++
	if step.Status != 0 {
		http.Error(w, "no", step.Status)
	} else {
		w.WriteHeader(http.StatusAccepted)
	}
	var message struct {
		ID json.RawMessage `json:"id"`
	}
	if err := json.Unmarshal(body, &message); err != nil {
		panic(err)
	}
	for _, reply := range step.Reply {
		s.events <- strings.ReplaceAll(reply, "$ID", string(message.ID))
	}
	if step.Close {
		close(s.closed)
	}
}

// shown is the result of a tool call as the marker tests look at it: the
// text of a text content and the Go type of any other.
func shown(result *sdk.CallToolResult) string {
	parts := []string{}
	for _, content := range result.Content {
		if text, ok := content.(*sdk.TextContent); ok {
			parts = append(parts, fmt.Sprintf("text %q", text.Text))
		} else {
			parts = append(parts, fmt.Sprintf("%T", content))
		}
	}
	return "content: " + strings.Join(parts, ", ")
}

func (s *scenario) run(t *testing.T) {
	server := httptest.NewServer(&scripted{scenario: s, events: make(chan string, 16), closed: make(chan struct{})})
	defer server.Close()
	ctx, cancel := context.WithTimeout(context.Background(), 10*time.Second)
	defer cancel()
	// As upstream's newEnv in marker_test.go connects.
	client := sdk.NewClient(&sdk.Implementation{Name: "test", Version: "v1.0.0"}, nil)
	session, err := client.Connect(ctx, &sdk.SSEClientTransport{Endpoint: server.URL}, nil)
	if err != nil {
		s.Outcomes = append(s.Outcomes, "error: "+strings.ReplaceAll(err.Error(), server.URL, "$URL"))
		return
	}
	s.Outcomes = append(s.Outcomes, "connected")
	for _, call := range s.Calls {
		// As upstream's mcpToolMarker calls.
		args := make(map[string]any)
		if call.Arguments != "" {
			if err := json.Unmarshal([]byte(call.Arguments), &args); err != nil {
				t.Fatal(err)
			}
		}
		result, err := session.CallTool(ctx, &sdk.CallToolParams{Name: call.Tool, Arguments: args})
		if err != nil {
			s.Outcomes = append(s.Outcomes, "error: "+strings.ReplaceAll(err.Error(), server.URL, "$URL"))
		} else {
			s.Outcomes = append(s.Outcomes, shown(result))
		}
	}
	// Give an answer that the client posts on its own time to arrive.
	time.Sleep(50 * time.Millisecond)
	session.Close()
}

const (
	discovered  = `{"jsonrpc":"2.0","id":$ID,"result":{"resultType":"complete","_meta":{"io.modelcontextprotocol/serverInfo":{"name":"gopls","version":"v1.0.0"}},"ttlMs":0,"cacheScope":"public","supportedVersions":["2025-11-25","2025-06-18","2025-03-26","2024-11-05"],"capabilities":{"logging":{},"tools":{"listChanged":true}}}}`
	initialized = `{"jsonrpc":"2.0","id":$ID,"result":{"capabilities":{"logging":{},"tools":{"listChanged":true}},"protocolVersion":"2025-11-25","serverInfo":{"name":"gopls","version":"v1.0.0"}}}`
)

// result is the answer to a call with the result text.
func result(text string) string {
	return `{"jsonrpc":"2.0","id":$ID,"result":` + text + `}`
}

// failure is the answer to a call with an error.
func failure(code int, message, rest string) string {
	return fmt.Sprintf(`{"jsonrpc":"2.0","id":$ID,"error":{"code":%d,"message":%q%s}}`, code, message, rest)
}

// content is the answer to a tool call with the content items.
func content(items string) string {
	return result(`{"content":[` + items + `]}`)
}

// connected is the steps of a session with gopls up to the first call,
// then steps.
func connected(steps ...step) []step {
	start := []step{{Reply: []string{discovered}}, {Reply: []string{initialized}}, {}}
	return append(start, steps...)
}

// answers is a session with gopls in which each call gets one reply.
func answers(name string, replies ...string) *scenario {
	var steps []step
	var calls []call
	for _, reply := range replies {
		steps = append(steps, step{Reply: []string{reply}})
		calls = append(calls, call{Tool: "go_workspace"})
	}
	return &scenario{Name: name, Steps: connected(steps...), Calls: calls}
}

var scenarios = []*scenario{
	{
		Name:  "gopls",
		Steps: connected(step{Reply: []string{content(`{"type":"text","text":"one\n"}`)}}, step{Reply: []string{content(`{"type":"text","text":"two"},{"type":"text","text":" and three\n"}`)}}),
		Calls: []call{{Tool: "go_workspace"}, {Tool: "go_search", Arguments: `{"query":"x","list":["a",1,null],"deep":{"b":true}}`}},
	},
	{
		Name:  "discover is no method",
		Steps: []step{{Reply: []string{failure(-32601, "method not found", "")}}, {Reply: []string{initialized}}, {}, {Reply: []string{content("")}}},
		Calls: []call{{Tool: "a"}},
	},
	{
		Name:  "discover names older versions",
		Steps: []step{{Reply: []string{failure(-32602, "unsupported protocol version", `,"data":{"supported":["2025-06-18"],"requested":"2026-07-28"}`)}}, {Reply: []string{initialized}}, {}},
	},
	{
		Name:  "discover offers nothing",
		Steps: []step{{Reply: []string{result(`{}`)}}, {Reply: []string{initialized}}, {}},
	},
	{
		Name:  "initialize is refused",
		Steps: []step{{Reply: []string{discovered}}, {Reply: []string{failure(-32603, "no session", "")}}},
		Calls: []call{{Tool: "a"}},
	},
	{
		Name:  "initialize answers an old version",
		Steps: []step{{Reply: []string{discovered}}, {Reply: []string{strings.ReplaceAll(initialized, "2025-11-25", "2024-11-05")}}, {}, {Reply: []string{content("")}}},
		Calls: []call{{Tool: "a"}},
	},
	{
		Name:  "initialize answers the version of March",
		Steps: []step{{Reply: []string{discovered}}, {Reply: []string{strings.ReplaceAll(initialized, "2025-11-25", "2025-03-26")}}, {}},
	},
	{
		Name:  "initialize answers the version of June",
		Steps: []step{{Reply: []string{discovered}}, {Reply: []string{strings.ReplaceAll(initialized, "2025-11-25", "2025-06-18")}}, {}},
	},
	{
		Name:  "initialize answers the version the server did not offer",
		Steps: []step{{Reply: []string{discovered}}, {Reply: []string{strings.ReplaceAll(initialized, "2025-11-25", "2026-07-28")}}, {}},
	},
	{
		Name:  "initialize answers an unknown version",
		Steps: []step{{Reply: []string{discovered}}, {Reply: []string{strings.ReplaceAll(initialized, "2025-11-25", "1999-01-01")}}, {}},
		Calls: []call{{Tool: "a"}},
	},
	{
		Name:  "initialize answers no version",
		Steps: []step{{Reply: []string{discovered}}, {Reply: []string{result(`{}`)}}, {}},
	},
	answers("errors",
		failure(-32602, `unknown tool "nope"`, ""),
		failure(-32603, "", ""),
		failure(0, "with data", `,"data":{"a":1}`),
		failure(-32000, "two\nlines", ""),
	),
	answers("contents",
		content(`{"type":"text","text":"a"},{"type":"image","data":"YQ==","mimeType":"image/png"},{"type":"audio","data":"YQ==","mimeType":"audio/wav"}`),
		content(`{"type":"resource_link","uri":"file:///a","name":"a"},{"type":"resource","resource":{"uri":"file:///a","text":"a"}}`),
		content(`{"type":"tool_use","id":"1","name":"a","input":{}},{"type":"tool_result","toolUseId":"1","content":[]}`),
		content(`{"type":"text"}`),
		content(`{"type":"text","text":""},{"type":"text","text":"\u00e9\t\"q\""}`),
		result(`{"content":[{"type":"text","text":"kept"}],"isError":true}`),
		result(`{"content":[{"type":"text","text":"with more"}],"structuredContent":{"a":1},"_meta":{"b":2}}`),
		content(`{"type":"text","text":null},{"type":"tool_result","toolUseId":"1","content":[{"type":"text","text":"in"},{"type":"resource","resource":{"uri":"file:///a","text":"a"}}]}`),
		content(`{"type":"tool_result","toolUseId":"1","content":null},{"type":"tool_result","toolUseId":"1"}`),
	),
	answers("contents that are refused",
		content(`{"type":"video"}`),
		content(`{"type":"text","text":"a"},null`),
		content(`{"text":"no type"}`),
		content(`{"type":"tool_result","toolUseId":"1","content":[{"type":"tool_use","id":"2","name":"a","input":{}}]}`),
		content(`{"type":"tool_result","toolUseId":"1","content":[{"type":"text","text":"in"},null]}`),
		content(`{"type":"tool_result","toolUseId":"1","content":[{"type":"video"}]}`),
		content(`{"type":null}`),
	),
	answers("results without contents",
		result(`{}`),
		result(`{"content":null}`),
		result(`{"content":[]}`),
		result(`null`),
	),
	{
		Name: "the server speaks between",
		Steps: connected(step{Reply: []string{
			`{"jsonrpc":"2.0","method":"notifications/message","params":{"level":"info","data":"hello"}}`,
			`{"jsonrpc":"2.0","method":"notifications/tools/list_changed","params":{}}`,
			`{"jsonrpc":"2.0","method":"notifications/unknown","params":{}}`,
			`{"jsonrpc":"2.0","id":99,"result":{"content":[{"type":"text","text":"for another call"}]}}`,
			content(`{"type":"text","text":"mine"}`),
		}}),
		Calls: []call{{Tool: "a"}},
	},
	{
		Name: "the server asks",
		Steps: connected(
			step{Reply: []string{`{"jsonrpc":"2.0","id":"p1","method":"ping"}`}},
			step{Reply: []string{`{"jsonrpc":"2.0","id":7,"method":"roots/list"}`}},
			step{Reply: []string{`{"jsonrpc":"2.0","id":8,"method":"sampling/createMessage","params":{"messages":[],"maxTokens":1}}`}},
			step{Reply: []string{`{"jsonrpc":"2.0","id":9,"method":"elicitation/create","params":{"message":"a","requestedSchema":{"type":"object"}}}`}},
			step{Reply: []string{`{"jsonrpc":"2.0","id":10,"method":"no/such"}`}},
			// The id is that of the call, which the client still waits for.
			step{Reply: []string{strings.ReplaceAll(content(`{"type":"text","text":"after the questions"}`), "$ID", "3")}},
		),
		Calls: []call{{Tool: "a"}},
	},
	{
		Name:  "a post is refused while connecting",
		Steps: []step{{Status: 404}},
		Calls: []call{{Tool: "a"}},
	},
	{
		Name:  "the first post of the handshake is refused",
		Steps: []step{{Reply: []string{discovered}}, {Status: 500}},
	},
	{
		Name:  "the notification is refused",
		Steps: []step{{Reply: []string{discovered}}, {Reply: []string{initialized}}, {Status: 400}},
	},
	{
		Name:  "a call is refused",
		Steps: connected(step{Status: 404}, step{Status: 415}, step{Reply: []string{content(`{"type":"text","text":"still there"}`)}}),
		Calls: []call{{Tool: "a"}, {Tool: "b"}, {Tool: "c"}},
	},
	{
		Name:  "the stream ends in a call",
		Steps: connected(step{Close: true}),
		Calls: []call{{Tool: "a"}, {Tool: "b"}},
	},
	{
		Name:  "an event is no message",
		Steps: connected(step{Reply: []string{`not json`}}),
		Calls: []call{{Tool: "a"}, {Tool: "b"}},
	},
	{
		Name:  "the stream ends while connecting",
		Steps: []step{{Close: true}},
	},
	{Name: "the get is refused", Get: 500},
	{Name: "the get is not found", Get: 404},
	{Name: "the first event is no endpoint", First: "message"},
	{Name: "the stream has no event", Silent: true},
}

// TestRgoplsDumpClient writes client.jsonl into the directory that
// RGOPLS_DUMP_DIR names: one scenario a line, with what the client sent
// and how each step ended.
func TestRgoplsDumpClient(t *testing.T) {
	dir := os.Getenv("RGOPLS_DUMP_DIR")
	if dir == "" {
		t.Skip("RGOPLS_DUMP_DIR is not set")
	}
	var out bytes.Buffer
	for _, scenario := range scenarios {
		scenario.run(t)
		if scenario.Sent == nil {
			scenario.Sent = []string{}
		}
		if scenario.Calls == nil {
			scenario.Calls = []call{}
		}
		if scenario.Steps == nil {
			scenario.Steps = []step{}
		}
		line, err := json.Marshal(scenario)
		if err != nil {
			t.Fatal(err)
		}
		out.Write(line)
		out.WriteByte('\n')
	}
	if err := os.WriteFile(filepath.Join(dir, "client.jsonl"), out.Bytes(), 0o644); err != nil {
		t.Fatal(err)
	}
}
