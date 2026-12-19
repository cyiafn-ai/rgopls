package main

import (
	"bufio"
	"bytes"
	"encoding/json"
	"fmt"
	"io"
	"math/rand"
	"os"
	"os/exec"
	"path/filepath"
	"regexp"
	"slices"
	"sort"
	"strconv"
	"strings"
	"sync"
	"time"
)

// A step is one thing the editor sends: a message, or bytes that are no
// message and end the session.
type step struct {
	raw  bool
	tool bool
	body string
	// reply makes the step an answer to the call gopls waits for, if
	// it waits for one: the member of the answer that says how the
	// call went. A session that cannot know the id of the call has
	// such steps.
	reply string
}

// A session is what was sent, how much came back after each step, and
// how gopls ended.
type session struct {
	steps []step
	// frames holds what gopls sent after each step and before the next:
	// first everything that is no log message, then the log messages.
	frames [][]string
	// closed says that gopls ended because its input did, and not by
	// itself.
	closed bool
	code   int
	stderr string
	// tool is the stand-in for the go command that the session finds,
	// if it finds one, and went is what the stand-in wrote down.
	tool string
	went string
}

func call(id any, method string, params ...string) step {
	return request(id, method, params)
}

func note(method string, params ...string) step {
	return request(nil, method, params)
}

func request(id any, method string, params []string) step {
	var body strings.Builder
	body.WriteString(`{"jsonrpc":"2.0"`)
	if id != nil {
		text, _ := json.Marshal(id)
		fmt.Fprintf(&body, `,"id":%s`, text)
	}
	fmt.Fprintf(&body, `,"method":%s`, strconv.Quote(method))
	if len(params) > 0 {
		body.WriteString(`,"params":` + params[0])
	}
	body.WriteString("}")
	return step{body: body.String()}
}

func result(id any, value string) step {
	text, _ := json.Marshal(id)
	return step{body: fmt.Sprintf(`{"jsonrpc":"2.0","id":%s,"result":%s}`, text, value)}
}

func refusal(id any, code int, message string) step {
	text, _ := json.Marshal(id)
	return step{body: fmt.Sprintf(`{"jsonrpc":"2.0","id":%s,"error":{"code":%d,"message":%s}}`, text, code, strconv.Quote(message))}
}

func raw(bytes string) step { return step{raw: true, body: bytes} }

// answering is the step that answers the call gopls waits for with
// member, a result or an error, and no step when it waits for none.
func answering(member string) step { return step{reply: member} }

var (
	initialize  = call(1, "initialize", "{}")
	initialized = note("initialized", "{}")
	shutdown    = call(2, "shutdown")
	exit        = note("exit")
)

// sessionSeeds are sessions that each show one thing gopls does.
var sessionSeeds = [][]step{
	{},
	{initialize},
	{initialize, initialized, shutdown, exit},
	{exit},
	{initialize, exit},
	{initialize, initialized, exit},
	{call(1, "shutdown"), exit},
	{initialize, shutdown, exit},
	{initialize, shutdown, call(3, "shutdown"), exit},
	{initialize, initialized, shutdown, call(3, "shutdown"), call(4, "exit")},
	{initialize, call(2, "initialize", "{}")},
	{initialize, initialized, call(2, "initialize")},
	{call(1, "shutdown"), initialize, call(3, "initialize")},
	{initialize, initialized, initialized, call(5, "x")},
	{initialize, call(2, "initialized", "{}"), call(3, "initialized", "{}"), call(4, "initialized")},
	{initialize, initialized, shutdown, call(3, "initialized", "{}")},
	{call(1, "foo/bar"), note("foo/baz"), call(2, "$/x"), call("s", "x", `[1,{"a":null}]`)},
	{call(1, "$/setTrace", `{"value":"off"}`), call(2, "$/progress", `{"token":1,"value":2}`), note("$/setTrace", `{"value":"off"}`)},
	{call(1, "$/setTrace", "5"), call(2, "$/progress", "[]"), call(3, "textDocument/willSave", `"x"`), call(4, "textDocument/willSave")},
	{call(1, "textDocument/declaration", "{}"), call(2, "workspace/willRenameFiles", "true"), call(3, "textDocument/moniker", "null")},
	{initialize, shutdown, call(3, "exit"), call(4, "x")},
	{initialize, call(3, "exit")},
	{call("a", "exit")},
	{call(1, "gopls/handshake", "{}"), call(2, "gopls/sessions"), call(3, "gopls/sessions", "7")},
	{call(1, "gopls/handshake", "5"), call(2, "gopls/handshake", "[]"), call(3, "gopls/handshake", `"x"`), call(4, "gopls/handshake", "true"), call(5, "gopls/handshake")},
	{call(1, "gopls/handshake", `{"logfile":"a","debugAddr":"b","goplsPath":"c","serverID":"7"}`), call(2, "gopls/sessions"), call(3, "gopls/handshake", `{"logfile":"<&>"}`), call(4, "gopls/sessions")},
	{call(1, "gopls/handshake", `{"logfile":5}`), call(2, "gopls/handshake", `{"LOGFILE":"l","debugaddr":[],"goplsPath":{}}`), call(3, "gopls/sessions")},
	{call(1, "gopls/handshake", `{"serverID":null,"logfile":null,"debugAddr":"d","other":5}`), call(2, "gopls/sessions")},
	{note("gopls/handshake", `{"logfile":"n \"q\" \t\u00e9\u2028"}`), note("gopls/sessions"), call(1, "gopls/sessions")},
	{call(1, "gopls/handshake", `{"logfile":"a","logfile":"b","debugAddr":"x","debugAddr":true}`), call(2, "gopls/sessions")},
	{call(1, "initialize", "5"), call(2, "initialize", "[]"), call(3, "initialize", `"x"`), call(4, "initialize", "null"), call(5, "initialize", "true")},
	{call(6, "initialized", "5"), call(7, "initialized", "null"), call(8, "shutdown", "5"), call(9, "initialize")},
	{call(1, "shutdown", "[]"), call(2, "initialize", "5"), call(3, "initialized", "[]"), call(4, "exit", "5")},
	{note("initialize", "{}"), call(1, "initialize", "{}"), note("shutdown"), call(2, "shutdown")},
	{note("initialize", "5"), note("initialized", "5"), note("shutdown", "5"), call(1, "initialized")},
	{initialized},
	{initialized, result(1, "null")},
	{initialized, result(1, "null"), result(2, "null"), initialize, initialized, call(5, "x"), call(6, "shutdown")},
	{initialized, refusal(1, -32601, "nope"), result(2, `{"a":1}`), initialize, call(5, "x"), call(6, "shutdown"), exit},
	{call(9, "initialized", "{}"), result(1, "null"), refusal(2, 7, "no <config> & \"more\""), call(10, "initialized"), call(6, "shutdown")},
	{initialized, result(1, "null"), refusal(2, 7, "no"), call(10, "initialized"), exit},
	{call(9, "initialized"), refusal(1, 0, ""), refusal(2, -32603, "second"), call(10, "shutdown"), call(11, "shutdown")},
	{initialized, result("1", "null"), result(2, "null"), result(7, "null"), call(1, "x"), result(1, "5")},
	{initialized, call(1, "x"), call(2, "shutdown"), result(1, "null"), exit, result(2, "null")},
	{initialized, exit},
	{initialized, result(1, "null"), exit},
	{call(1, "initialized"), note("$/cancelRequest", `{"id":1}`), result(1, "null"), result(2, "null")},
	{call(1, "initialized"), call("c1", "$/cancelRequest", `{"id":1}`), result(1, "null"), result(2, "null"), call(3, "x")},
	{call(1, "x"), call("c1", "$/cancelRequest", `{"id":1}`), call("c2", "$/cancelRequest", "5"), note("$/cancelRequest", "[]")},
	{initialize, result(1, "null"), refusal(1, 1, "x"), initialized, shutdown, exit},
	{initialize, initialized, shutdown, exit, call(4, "x")},
	{raw("Content-Length: x\r\n\r\n")},
	{call(1, "x"), raw("hello\r\n\r\n")},
	{call(1, "x"), raw("Content-Length: 3\r\n\r\n{{{")},
	{initialize, raw("Content-Len")},
	{initialize, raw("Content-Length: 10\r\n\r\n")},
	{initialize, raw("Content-Length: 10\r\n\r\n{\"a")},
	{raw("Content-Length: 10\r\n")},
	{raw("Foo: 1\r\n\r\n")},
	{raw("Content-Length: 0\r\n\r\n")},
	{raw("Content-Length: 2\r\n\r\n{}")},
	{initialized, raw("Content-Length: 2\r\n\r\n[]")},
	{initialize, shutdown, raw("Content-Length: 4\r\n\r\nnull")},
	{call(1, "gopls/handshake", `{"logfile":"a","debugAddr":"b"}`), call(2, "gopls/handshake", `{"logfile":"c","logfile":null,"debugAddr":null}`), call(3, "gopls/sessions")},
	{call(1, "gopls/handshake", `{"logfile":"a"}`), initialize, initialized, shutdown, call(3, "gopls/sessions"), call(4, "gopls/handshake", `{"logfile":"b"}`), call(5, "gopls/sessions")},
}

// A misfit is a request with parameters that gopls cannot decode. It
// decodes them before anything else, so its answer is the error of the
// decoder, whether it has the method or not and whatever state it is in.
type misfit struct{ method, params string }

var misfits = []misfit{
	{"textDocument/hover", `{"position":{"line":-1}}`},
	{"textDocument/hover", `{"textDocument":{"uri":"http://x"}}`},
	{"textDocument/hover", `{"textDocument":{"uri":5}}`},
	{"textDocument/hover", `{"TEXTDOCUMENT":[],"position":5}`},
	{"textDocument/definition", `{"position":{"character":1.5}}`},
	{"textDocument/completion", `{"context":{"triggerKind":"x"}}`},
	{"textDocument/didOpen", `{"textDocument":{"uri":"file:///a%zz","languageId":"go","version":1,"text":""}}`},
	{"textDocument/didOpen", `{"textDocument":{"version":2147483648}}`},
	{"textDocument/didChange", `{"contentChanges":[{},{"text":5}]}`},
	{"textDocument/didChange", `{"contentChanges":{"0":1}}`},
	{"textDocument/didSave", `{"text":5}`},
	{"textDocument/didClose", `{"textDocument":"x"}`},
	{"textDocument/codeAction", `{"context":{"diagnostics":[{"message":5}]}}`},
	{"textDocument/codeAction", `{"context":{"only":["a",1]}}`},
	{"codeAction/resolve", `{"edit":{"documentChanges":[{"kind":"x"}]}}`},
	{"codeAction/resolve", `{"edit":{"documentChanges":[{"kind":"create","uri":5}]}}`},
	{"codeAction/resolve", `{"edit":{"changes":{"file:///a":[{"range":{"start":"x"}}]}}}`},
	{"codeAction/resolve", `{"edit":{"changeAnnotations":{"a/b~c":{"label":5}}}}`},
	{"codeAction/resolve", `{"title":"t","title":5,"kind":[]}`},
	{"completionItem/resolve", `{"textEdit":5}`},
	{"completionItem/resolve", `{"documentation":[]}`},
	{"workspace/executeCommand", `{"command":5}`},
	{"workspace/executeCommand", `{"arguments":{}}`},
	{"workspace/didChangeConfiguration", `{"settings":1e999}`},
	{"workspace/didChangeWatchedFiles", `{"changes":[{"uri":"file:///a","type":"x"}]}`},
	{"workspace/didChangeWorkspaceFolders", `{"event":{"added":[{"uri":"file:///a","name":5}]}}`},
	{"workspace/symbol", `{"query":5}`},
	{"textDocument/rename", `{"newName":null,"position":[]}`},
	{"textDocument/formatting", `{"options":{"tabSize":-1}}`},
	{"textDocument/semanticTokens/range", `{"range":{"end":{"line":4294967296}}}`},
	{"textDocument/inlayHint", `{"range":5}`},
	{"inlayHint/resolve", `{"label":"x"}`},
	{"window/workDoneProgress/cancel", `{"token":1e999}`},
	{"$/setTrace", `{"value":5}`},
	{"$/progress", `{"token":{"a":[1e999]}}`},
	{"initialize", `{"capabilities":5}`},
	{"initialize", `{"processId":"x"}`},
	{"initialize", `{"rootUri":"http://x","capabilities":{}}`},
	{"initialize", `{"capabilities":{"workspace":{"configuration":"yes"}}}`},
	{"initialize", `{"workspaceFolders":[{"uri":"file:///a","name":"a"},{"uri":5}]}`},
}

// misfitSeeds are sessions that send every misfit once, five to a
// session, between an initialize and a shutdown that must still work.
func misfitSeeds() [][]step {
	var seeds [][]step
	for at := 0; at < len(misfits); at += 5 {
		steps := []step{call("i", "initialize", "{}")}
		for n, m := range misfits[at:min(at+5, len(misfits))] {
			if n == 3 {
				steps = append(steps, note(m.method, m.params))
			} else {
				steps = append(steps, call(at+n, m.method, m.params))
			}
		}
		seeds = append(seeds, append(steps, call("s", "shutdown")))
	}
	return seeds
}

// unimplemented are some of the methods gopls knows and does not have.
var unimplemented = []string{
	"$/progress", "$/setTrace", "textDocument/colorPresentation", "textDocument/declaration", "workspace/diagnostic",
	"notebookDocument/didChange", "workspace/didDeleteFiles", "textDocument/documentColor", "textDocument/inlineValue",
	"textDocument/linkedEditingRange", "textDocument/moniker", "textDocument/onTypeFormatting",
	"textDocument/rangeFormatting", "inlayHint/resolve", "codeLens/resolve", "completionItem/resolve",
	"documentLink/resolve", "workspaceSymbol/resolve", "textDocument/semanticTokens/full/delta",
	"workspace/willCreateFiles", "textDocument/willSave", "textDocument/willSaveWaitUntil",
	"workspace/textDocumentContent", "textDocument/inlineCompletion", "textDocument/rangesFormatting",
}

var (
	shapes      = []string{"5", "[]", `"x"`, "true", "null", "{}", "{}", "{}"}
	unknown     = []string{"x", "$/x", "textDocument/nosuch", "gopls/nosuch", "Initialize", "exit ", "shutDown"}
	handshakes  = []string{"{}", "{}", `{"logfile":"a"}`, `{"debugAddr":"b"}`, `{"logfile":"l","debugAddr":"d","serverID":"s","goplsPath":"p"}`, `{"logfile":5}`, `{"DebugAddr":"B","LogFile":null}`, `{"goplsPath":[]}`, "5", "[]", "null"}
	cancels     = []string{`{"id":1}`, `{"id":2}`, `{"id":"3"}`, "5", `{"id":null}`, "{}"}
	initParams  = []string{"{}", "{}", "{}", "null", `{"processId":1,"capabilities":{}}`, `{"capabilities":{},"clientInfo":{"name":"x"}}`, "5", "[]"}
	rawEndings  = []string{"Content-Length: x\r\n\r\n", "hello\r\n\r\n", "Content-Length: 3\r\n\r\n{{{", "Content-Len", "Content-Length: 9\r\n\r\n{", "Content-Length: 2\r\n\r\n{}", "\r\n"}
	answerTexts = []string{"null", "null", "{}", "5", `"x"`, "[]", `[{"hoverKind":"x"}]`, `[{"pullDiagnostics":true},null,5]`, `[{"verboseWorkDoneProgress":true}]`}
	// gopls dies of a token that is a list or an object.
	tokens = []string{"{}", `{"token":"x"}`, `{"token":"1"}`, `{"token":5}`, `{"token":null}`, `{"token":-1.5e300}`, `{"token":"a\"<b>\n"}`, `{"token":false}`, "5"}
)

// randomSession builds a session out of the things the seeds are made
// of, in any order: the four lifecycle methods most often, then the
// methods gopls does not have, handshakes, changes to the settings,
// cancellations of requests and of work, answers to what gopls asks,
// and what an editor does with files.
func randomSession(rng *rand.Rand) []step {
	var steps []step
	next, cancelled := 1, 0
	pick := func(from []string) string { return from[rng.Intn(len(from))] }
	send := func(method string, params ...string) {
		if rng.Intn(5) == 0 {
			steps = append(steps, request(nil, method, params))
			return
		}
		var id any = next
		if rng.Intn(12) == 0 {
			id = strconv.Itoa(next)
		}
		next++
		steps = append(steps, request(id, method, params))
	}
	maybe := func(from []string) []string {
		if rng.Intn(3) == 0 {
			return nil
		}
		return []string{pick(from)}
	}
	for n := 1 + rng.Intn(9); n > 0; n-- {
		switch roll := rng.Intn(150); {
		case roll >= 122:
			var id any
			if rng.Intn(5) > 0 {
				id = next
				next++
			}
			steps = append(steps, documentStep(rng, id))
		case roll >= 118:
			send("window/workDoneProgress/cancel", maybe(tokens)...)
		case roll >= 110:
			send("workspace/didChangeConfiguration", maybe(shapes)...)
		case roll >= 100:
			m := misfits[rng.Intn(len(misfits))]
			send(m.method, m.params)
		case roll < 8:
			send("initialize", randomEditor(rng))
		case roll < 16:
			send("initialize", maybe(initParams)...)
		case roll < 32:
			send("initialized", maybe(shapes)...)
		case roll < 46:
			send("shutdown", maybe(shapes)...)
		case roll < 52:
			send("exit", maybe(shapes)...)
		case roll < 60:
			send(pick(unknown), maybe(shapes)...)
		case roll < 70:
			send(pick(unimplemented), maybe(shapes)...)
		case roll < 78:
			send("gopls/handshake", maybe(handshakes)...)
		case roll < 83:
			send("gopls/sessions", maybe(shapes)...)
		case roll < 87:
			cancelled++
			steps = append(steps, call("c"+strconv.Itoa(cancelled), "$/cancelRequest", pick(cancels)))
		case roll < 89:
			steps = append(steps, note("$/cancelRequest", pick(cancels)))
		case roll < 96:
			steps = append(steps, result(1+rng.Intn(6), pick(answerTexts)))
		default:
			steps = append(steps, refusal(1+rng.Intn(3), rng.Intn(3)-32601, pick([]string{"no", "", "a <b>"})))
		}
	}
	if rng.Intn(12) == 0 {
		steps = append(steps, raw(pick(rawEndings)))
	}
	return steps
}

// message is the members of a message that the recorder looks at.
type message struct {
	ID     json.RawMessage `json:"id"`
	Method string          `json:"method"`
	Params json.RawMessage `json:"params"`
}

func (m message) isCall() bool     { return m.Method != "" && m.ID != nil }
func (m message) isResponse() bool { return m.Method == "" && m.ID != nil }

// client is the editor's side of one running gopls.
type client struct {
	stdin  io.WriteCloser
	frames chan string
	// logfile and debugAddr are what the last handshake that gopls
	// accepted said, which a sentinel repeats so that it changes nothing.
	logfile, debugAddr string
	// pending says that a sentinel is on its way and not answered.
	pending          bool
	sawReply, sawLog bool
	// awaiting holds the ids of the calls sent that have no answer yet.
	awaiting []string
	// blocked is the id of a call from gopls that has no answer yet.
	blocked json.RawMessage
	// unheard says that the call is one gopls does not give up when
	// the request that made it is cancelled: the one for a token.
	unheard bool
	// running is the id of the last request sent, if it is a call. It
	// is the one that asked when gopls waits for an answer, because
	// nothing else is sent to it until it has one.
	running json.RawMessage
	// ended says that gopls has closed its output.
	ended bool
	// loud says that goroutines of gopls may send something after the
	// request that started them is answered: the session may turn
	// verboseWorkDoneProgress on, which reports the progress of work,
	// or it names a file, which is diagnosed.
	loud bool
	// tokens are the tokens of work-done progress that gopls has made
	// up, in the order it first named them.
	tokens []string
	// viewed says that gopls has made a view, and delay is how long
	// its views wait before they diagnose a change in full. quiet is
	// how long gopls must say nothing before a step of a loud session
	// counts as over.
	viewed bool
	delay  time.Duration
	quiet  time.Duration
}

// lull is how long a loud session waits for more after a step that
// starts no diagnosis of a view.
const lull = 200 * time.Millisecond

// wait is the setting that says how long a view waits before it
// diagnoses a change in full, as an initialize names it.
var wait = regexp.MustCompile(`"diagnosticsDelay":"([^"]*)"`)

// heard sets how long the answers to the step body are waited for. A
// change to a file is diagnosed by each view on a goroutine, at once
// and again after the delay of the session.
func (c *client) heard(m message, body string) {
	if m.Method == "initialize" {
		c.delay = time.Second
		if named := wait.FindStringSubmatch(body); named != nil {
			c.delay, _ = time.ParseDuration(named[1])
		}
	}
	c.quiet = lull
	// A delay of a minute or more is one that a session does not wait
	// for: the diagnosis in full never comes.
	if c.viewed && c.delay < time.Minute && strings.HasPrefix(m.Method, "textDocument/did") {
		c.quiet += c.delay
	}
}

const sentinel = "$sync"

// stamp is the time at the start of a log message.
var stamp = regexp.MustCompile(`"message":"\d{4}/\d\d/\d\d \d\d:\d\d:\d\d `)

// madeUp is a token of work-done progress as gopls makes them up: a
// random number in a string.
var madeUp = regexp.MustCompile(`"token":"\d+"`)

// named puts the place of each token gopls made up in body where the
// token is, counted from 1 in the order gopls first named them. An
// error of gopls names a token in quotes inside its text.
func (c *client) named(body string) string {
	body = madeUp.ReplaceAllStringFunc(body, func(found string) string {
		at := slices.Index(c.tokens, found)
		if at < 0 {
			at = len(c.tokens)
			c.tokens = append(c.tokens, found)
		}
		return fmt.Sprintf(`"token":"$%d"`, at+1)
	})
	for at, known := range c.tokens {
		digits := strings.TrimSuffix(strings.TrimPrefix(known, `"token":"`), `"`)
		body = strings.ReplaceAll(body, `\"`+digits+`\"`, fmt.Sprintf(`\"$%d\"`, at+1))
	}
	return body
}

// placed is a token in a step by its place among those gopls made up.
var placed = regexp.MustCompile(`"token":"\$(\d+)"`)

// unnamed puts the tokens gopls made up in the step body where the
// step names them by their places, so that an editor can name work
// that goes on.
func (c *client) unnamed(body string) string {
	return placed.ReplaceAllStringFunc(body, func(found string) string {
		at, _ := strconv.Atoi(placed.FindStringSubmatch(found)[1])
		if at < 1 || at > len(c.tokens) {
			return found
		}
		return c.tokens[at-1]
	})
}

func frame(body string) string {
	return fmt.Sprintf("Content-Length: %d\r\n\r\n%s", len(body), body)
}

// read sends every message of gopls's output down frames, and closes it
// at the end of the output.
func read(out io.Reader, frames chan<- string) {
	defer close(frames)
	in := bufio.NewReader(out)
	for {
		length := 0
		for {
			line, err := in.ReadString('\n')
			if err != nil {
				return
			}
			line = strings.TrimSpace(line)
			if line == "" {
				break
			}
			if value, ok := strings.CutPrefix(line, "Content-Length: "); ok {
				length, _ = strconv.Atoi(value)
			}
		}
		body := make([]byte, length)
		if _, err := io.ReadFull(in, body); err != nil {
			return
		}
		frames <- string(body)
	}
}

// sync sends a sentinel unless one is on its way. A sentinel is a
// handshake, which gopls answers with a result and a log message. Log
// messages go out in order, so once both have come back gopls has sent
// every log message that the steps so far make it send. It may still be
// writing the answer to the step before the sentinel, because it lets
// the next request start first: answers are waited for one by one.
func (c *client) sync() {
	if c.pending {
		return
	}
	params, _ := json.Marshal(map[string]string{"serverID": sentinel, "logfile": c.logfile, "debugAddr": c.debugAddr})
	io.WriteString(c.stdin, frame(call(sentinel, "gopls/handshake", string(params)).body))
	c.pending, c.sawReply, c.sawLog = true, false, false
}

// take waits for the next message of gopls and adds it to got, unless
// it answers a sentinel.
func (c *client) take(got []string) []string {
	var body string
	var open bool
	select {
	case body, open = <-c.frames:
	case <-time.After(10 * time.Second):
		panic(fmt.Sprintf("gopls sent nothing for 10 seconds; awaiting %v, so far: %s", c.awaiting, strings.Join(got, "\n")))
	}
	if !open {
		c.ended = true
		return got
	}
	return c.taken(body, got)
}

// taken adds the message body of gopls to got, unless it answers a
// sentinel.
func (c *client) taken(body string, got []string) []string {
	var m message
	json.Unmarshal([]byte(body), &m)
	switch {
	case m.isResponse() && string(m.ID) == strconv.Quote(sentinel):
		c.sawReply = true
	case m.Method == "window/logMessage" && strings.Contains(string(m.Params), `server=\"`+sentinel+`\"`):
		c.sawLog = true
	default:
		if m.isCall() {
			c.blocked = m.ID
			c.unheard = m.Method == "window/workDoneProgress/create"
		}
		if at := slices.Index(c.awaiting, string(m.ID)); m.isResponse() && at >= 0 {
			c.awaiting = slices.Delete(c.awaiting, at, at+1)
		}
		c.viewed = c.viewed || strings.Contains(body, viewLog)
		got = append(got, c.named(body))
	}
	if c.sawReply && c.sawLog {
		c.pending = false
	}
	return got
}

// settle collects what gopls sends until every call and the sentinel
// are answered, or until gopls asks something and waits for the answer.
// No sentinel gets through then, so the log messages that gopls may
// still be sending are waited for by the clock. So is everything in a
// loud session, where a goroutine of gopls may still report progress,
// and ask for a token to do so, when the queue of requests is empty.
func (c *client) settle(got []string) []string {
	for (c.pending || len(c.awaiting) > 0) && c.blocked == nil && !c.ended {
		got = c.take(got)
	}
	for (c.blocked != nil || c.loud) && !c.ended {
		select {
		case body, open := <-c.frames:
			switch {
			case !open:
				c.ended = true
			case c.loud:
				got = c.taken(body, got)
			case !strings.Contains(body, `"method":"window/logMessage"`):
				panic("gopls sent this while it waited for an answer: " + body)
			default:
				got = append(got, body)
			}
		case <-time.After(c.quiet):
			return got
		}
	}
	return got
}

// await collects what gopls sends up to the answer to the call id, which
// gopls gives without waiting for its turn.
func (c *client) await(id json.RawMessage, got []string) []string {
	for slices.Contains(c.awaiting, string(id)) && !c.ended {
		got = c.take(got)
	}
	return got
}

// cancelled collects what gopls sends after the editor has cancelled a
// request while gopls waits for an answer. If the request is the one
// that asked, gopls gives the call up and says so with a cancellation
// of its own, and goes on. If it is another one, nothing comes. Nothing
// comes either while gopls asks for a token: it waits for that answer
// whatever happens to the request.
func (c *client) cancelled(sent message, got []string) []string {
	var named struct {
		ID json.RawMessage `json:"id"`
	}
	if json.Unmarshal(sent.Params, &named) != nil || c.running == nil || !bytes.Equal(named.ID, c.running) || c.unheard {
		return got
	}
	// It can come before the answer to the cancellation, which the
	// caller has waited for, or after it.
	want := fmt.Sprintf(`{"jsonrpc":"2.0","method":"$/cancelRequest","params":{"id":%s}}`, c.blocked)
	for !slices.Contains(got, want) {
		if got = c.take(got); c.ended {
			return got
		}
	}
	c.blocked = nil
	return c.settle(got)
}

// drain collects what gopls sends until its output ends.
func (c *client) drain(got []string) []string {
	for !c.ended {
		got = c.take(got)
	}
	return got
}

// noted keeps what a handshake in body leaves behind, if gopls accepts
// it: it decodes the parameters into a struct of the same shape.
func (c *client) noted(m message) {
	if m.Method != "gopls/handshake" {
		return
	}
	var said struct{ ServerID, Logfile, DebugAddr, GoplsPath string }
	// gopls has no parameters to decode when they are null.
	if string(m.Params) != "null" && json.Unmarshal(m.Params, &said) == nil {
		c.logfile, c.debugAddr = said.Logfile, said.DebugAddr
	}
}

// publishes is the method that tells the editor what is wrong with a
// file.
const publishes = "textDocument/publishDiagnostics"

// ends says whether the message body of gopls tells the editor that a
// piece of work is over: the end of work-done progress, or the message
// that an editor without it is shown instead. gopls sends it from a
// goroutine that waits for the work.
func ends(method, body string) bool {
	switch method {
	case "$/progress":
		return strings.Contains(body, `"value":{"kind":"end"`)
	case "window/showMessage":
		return strings.Contains(body, `"params":{"type":3,`)
	}
	return false
}

// sortedFolders is body with the folders in order that it lists as
// without a view, if it is the message that does: gopls lists them in
// the order of a map. The lines are split in the JSON text, which the
// test in src/serve/tests/sessions.rs does the same way.
func sortedFolders(body string) string {
	if !strings.Contains(body, `"message":"Error loading workspace folders (`) {
		return body
	}
	lines := strings.Split(body, `\n`)
	sort.Strings(lines[1 : len(lines)-1])
	return strings.Join(lines, `\n`)
}

// watchers finds the list of what an editor is to watch in the JSON
// text of a registration.
var watchers = regexp.MustCompile(`"watchers":\[\{(.*?)\}\]`)

// sortedWatchers is body with what the editor is to watch in order, if
// it is a registration for watched files: gopls lists the patterns in
// the order of a map. The list is split in the JSON text, which the
// test in src/serve/tests/sessions.rs does the same way.
func sortedWatchers(body string) string {
	return watchers.ReplaceAllStringFunc(body, func(list string) string {
		items := strings.Split(watchers.FindStringSubmatch(list)[1], "},{")
		sort.Strings(items)
		return `"watchers":[{` + strings.Join(items, "},{") + "}]"
	})
}

// settled is body with the error that gopls gives half of the time when
// it loads a folder for a request that is already cancelled: the runner
// of its go commands picks between a free slot and the cancelled
// context with a select, and only the slot leads to the wording of a go
// command that failed, which is the one kept here.
func settled(body string) string {
	const bare = `"message":"Error loading packages: context canceled"`
	const run = `"message":"Error loading packages: err: context canceled: stderr: "`
	return strings.Replace(body, bare, run, 1)
}

// took is how long gopls says a load of packages took, in the JSON
// text of a log message.
var took = regexp.MustCompile(`duration=[^\\"]*`)

// loadLog opens the log message that tells of a load of packages,
// after the time.
const loadLog = " go/packages.Load #"

// viewLog opens the log message that tells of a new view, after the
// time. gopls writes it before it goes on to load the packages of the
// view on a goroutine of its own.
const viewLog = " Created View (#"

// ofView finds the number of the view that a log message is about, in
// the JSON text of the message.
var ofView = regexp.MustCompile(`view_id=\\"(\d+)\\"`)

// overlaid finds the directory gopls makes up for the unsaved texts
// it hands a go command, whose name the log of the command has with
// the setting verboseOutput.
var overlaid = regexp.MustCompile(`gocommand-\d+`)

// spent finds how long a go command took in the JSON text of the log
// message that gopls writes of it with the setting verboseOutput.
var spent = regexp.MustCompile(` 15:04:05 [^ ]+ for GOROOT=`)

// ordered puts what gopls sent after one step in an order that does not
// change from run to run: the answer to the step if it is a
// cancellation, which gopls gives while a request may be running, then
// its other answers, then what it asks and tells the editor, then the
// diagnostics of files, sorted, then the ends of work, sorted, then the
// log messages. gopls sends the last three kinds from goroutines of
// their own, the diagnostics file by file in the order of a Go map,
// and a goroutine that goes on after its request can ask before the
// answer to the request is written. It loads the packages of each view
// from a goroutine too, and diagnoses each view from one, so the log
// messages of a step with two new views, two loads or messages about
// two views are sorted, and so are those of a step in which gopls
// tells of each go command of a load. It takes out the time, how long a load took, the path of
// the binary and the directory of the session, and writes $HOME for
// the directory above that one, where the PATH of the session is.
func ordered(got []string, gopls, ws string, sent message) []string {
	var early, answers, first, told, over, logs []string
	path, _ := json.Marshal(gopls)
	loads, views, verbose := 0, 0, false
	about := map[string]bool{}
	for _, body := range got {
		body = strings.ReplaceAll(body, string(path), `"$GOPLS"`)
		body = strings.ReplaceAll(strings.ReplaceAll(body, ws, place), filepath.Dir(ws), above)
		body = sortedWatchers(settled(sortedFolders(body)))
		var m message
		json.Unmarshal([]byte(body), &m)
		switch {
		case m.Method == "window/logMessage":
			body = stamp.ReplaceAllString(body, `"message":"2006/01/02 15:04:05 `)
			if strings.Contains(body, viewLog) {
				views++
			}
			if named := ofView.FindStringSubmatch(body); named != nil {
				about[named[1]] = true
			}
			if strings.Contains(body, loadLog) {
				loads++
				body = took.ReplaceAllString(body, "duration=0s")
			}
			if spent.MatchString(body) {
				// The commands of a load run side by side.
				verbose = true
				body = spent.ReplaceAllString(body, " 15:04:05 0s for GOROOT=")
			}
			if strings.Contains(body, " GOROOT=") {
				body = overlaid.ReplaceAllLiteralString(body, "gocommand-$N")
			}
			logs = append(logs, body)
		case sent.Method == "$/cancelRequest" && m.isResponse() && bytes.Equal(m.ID, sent.ID):
			early = append(early, body)
		case m.isResponse():
			if sent.Method == "textDocument/documentHighlight" {
				body = sortedHighlights(body)
			}
			if sent.Method == "textDocument/rename" {
				body = steadyRename(body)
			}
			if strings.HasPrefix(sent.Method, "textDocument/semanticTokens/") {
				body = untimed(body)
			}
			if sent.Method == soughtMethod {
				body = steadySymbols(body)
			}
			answers = append(answers, body)
		case m.Method == publishes:
			told = append(told, body)
		case ends(m.Method, body):
			over = append(over, body)
		default:
			first = append(first, body)
		}
	}
	// What gopls tells of one file it tells in an order that counts:
	// the last is what the editor shows.
	sort.SliceStable(told, func(i, j int) bool { return fileOf(told[i]) < fileOf(told[j]) })
	sort.Strings(over)
	if loads > 1 || views > 1 || verbose || len(about) > 1 {
		sort.Strings(logs)
	}
	return slices.Concat(early, answers, first, told, over, logs)
}

// fileOf is the URI of the file that the message body tells the
// diagnostics of.
func fileOf(body string) string {
	var m struct {
		Params struct {
			URI string `json:"uri"`
		} `json:"params"`
	}
	json.Unmarshal([]byte(body), &m)
	return m.Params.URI
}

// withoutGo is the variables env without those the go command reads,
// which record.sh sets for its own use of it. A stand-in for the go
// command writes some of them down, and gopls reads GOWORK and
// GOPACKAGESDRIVER itself.
func withoutGo(env []string) []string {
	var kept []string
	for _, variable := range env {
		if !strings.HasPrefix(variable, "GO") {
			kept = append(kept, variable)
		}
	}
	return kept
}

// record plays steps to a new gopls and returns what it did. The gopls
// runs in a directory of its own with the files of [furnish], which a
// step names as $DIR, and finds no go command.
func record(gopls, dir string, steps []step) session {
	home, err := os.MkdirTemp(dir, "home")
	if err != nil {
		panic(err)
	}
	ws, bin := filepath.Join(home, "ws"), filepath.Join(home, "bin")
	furnish(ws)
	if err := os.Mkdir(bin, 0o755); err != nil {
		panic(err)
	}
	install(bin, steps)
	cmd := exec.Command(gopls)
	cmd.Dir = ws
	cmd.Env = append(withoutGo(os.Environ()), "HOME="+home, "XDG_CONFIG_HOME="+home, "PATH="+bin)
	var stderr bytes.Buffer
	cmd.Stderr = &stderr
	stdin, _ := cmd.StdinPipe()
	stdout, _ := cmd.StdoutPipe()
	if err := cmd.Start(); err != nil {
		panic(err)
	}
	c := &client{stdin: stdin, frames: make(chan string, 64), quiet: lull}
	go read(stdout, c.frames)
	var s session
	for _, st := range steps {
		if st.tool {
			// A go command takes its time, and what gopls says of a
			// folder afterwards is waited for.
			s.tool, c.loud = st.body, true
			continue
		}
		c.loud = c.loud || strings.Contains(st.body, `"verboseWorkDoneProgress":true`) || strings.Contains(st.body, place)
		if st.reply != "" {
			if c.blocked == nil {
				continue
			}
			st = step{body: fmt.Sprintf(`{"jsonrpc":"2.0","id":%s,%s}`, c.blocked, st.reply)}
		}
		var got []string
		sent := c.unnamed(strings.ReplaceAll(st.body, place, ws))
		if st.raw {
			s.steps = append(s.steps, st)
			io.WriteString(stdin, sent)
			s.frames = append(s.frames, got)
			break
		}
		var m message
		json.Unmarshal([]byte(sent), &m)
		if c.blocked != nil && !m.isResponse() && m.Method != "$/cancelRequest" {
			// Requests that pile up behind the one that waits are
			// answered in a burst, in an order that differs from run
			// to run. The tests of the queue cover them.
			continue
		}
		s.steps = append(s.steps, st)
		io.WriteString(stdin, frame(sent))
		c.noted(m)
		c.heard(m, sent)
		// gopls answers no call whose answer it cannot write. The
		// seeds give such a call an id that starts with "unanswered".
		if m.isCall() && m.Method != "exit" && !strings.HasPrefix(string(m.ID), `"unanswered`) {
			c.awaiting = append(c.awaiting, string(m.ID))
		}
		switch {
		case m.isResponse() && bytes.Equal(m.ID, c.blocked):
			c.blocked = nil
			got = c.settle(got)
		case c.blocked != nil && m.Method == "$/cancelRequest":
			got = c.cancelled(m, c.await(m.ID, got))
		case c.blocked != nil:
			// An answer to nothing.
		case m.Method == "exit":
			got = c.drain(got)
		default:
			if !m.isResponse() {
				c.running = m.ID
			}
			c.sync()
			got = c.settle(got)
		}
		s.frames = append(s.frames, ordered(got, gopls, ws, m))
		if c.ended {
			break
		}
	}
	s.closed = !c.ended
	stdin.Close()
	rest := ordered(c.drain(nil), gopls, ws, message{})
	if len(rest) > 0 {
		if len(s.frames) == 0 {
			panic("gopls spoke first: " + strings.Join(rest, "\n"))
		}
		last := len(s.frames) - 1
		s.frames[last] = append(s.frames[last], rest...)
	}
	done := make(chan error, 1)
	go func() { done <- cmd.Wait() }()
	select {
	case err := <-done:
		if exit, ok := err.(*exec.ExitError); ok {
			s.code = exit.ExitCode()
		} else if err != nil {
			panic(err)
		}
	case <-time.After(20 * time.Second):
		cmd.Process.Kill()
		panic("gopls did not end")
	}
	s.stderr = stderr.String()
	s.went = notes(home, ws)
	return s
}

// input is the part of a record that the test plays: one line a step,
// with the number of messages to wait for after it, then how the
// session ends.
func (s session) input() string {
	var text strings.Builder
	if s.tool != "" {
		fmt.Fprintf(&text, "go 0 %s\n", strconv.Quote(s.tool))
	}
	for i, st := range s.steps {
		kind := "msg"
		if st.raw {
			kind = "raw"
		}
		fmt.Fprintf(&text, "%s %d %s\n", kind, len(s.frames[i]), strconv.Quote(st.body))
	}
	if s.closed {
		text.WriteString("close")
	} else {
		text.WriteString("wait")
	}
	return text.String()
}

// answer is the part of a record that the test compares: one line a
// step with what gopls sent, then the exit code and the standard error.
func (s session) answer() string {
	var text strings.Builder
	for _, got := range s.frames {
		text.WriteString(quoted(got) + "\n")
	}
	fmt.Fprintf(&text, "exit %d\nerr %s", s.code, strconv.Quote(s.stderr))
	if s.tool != "" {
		fmt.Fprintf(&text, "\ngo %s", strconv.Quote(s.went))
	}
	return text.String()
}

// seedGroups are the seed sessions by what they are about. The gate
// keeps each group in a file of its own, src/serve/tests/<name>.tsv,
// because a file that a test includes must stay under a megabyte.
func seedGroups() map[string][][][]step {
	return map[string][][][]step{
		"sessions":       {sessionSeeds, misfitSeeds(), editorSeeds()},
		"settings":       {configuredSeeds(), changeSeeds()},
		"progress":       {progressSeeds()},
		"documents":      {documentSeeds()},
		"folders":        {folderSeeds()},
		"goenv":          {goenvSeeds()},
		"loads":          {loadSeeds()},
		"kept":           {keptSeeds()},
		"files":          {fileSeeds()},
		"asked":          {askedSeeds()},
		"taken":          {takenSeeds()},
		"retuned":        {retunedSeeds()},
		"landed":         {landedSeeds()},
		"reloaded":       {reloadedSeeds()},
		"folded":         {foldedSeeds()},
		"selected":       {selectedSeeds()},
		"symbolled":      {symbolledSeeds()},
		"formatted":      {formattedSeeds()},
		"typed":          {typedSeeds()},
		"highlit":        {highlitSeeds()},
		"defined":        {definedSeeds()},
		"referenced":     {referencedSeeds()},
		"hovered":        {hoveredSeeds()},
		"hoveredexpr":    {hoveredExprSeeds()},
		"hoveredvar":     {hoveredVarSeeds()},
		"hoveredfield":   {hoveredFieldSeeds()},
		"hoveredfunc":    {hoveredFuncSeeds()},
		"hoveredbuiltin": {hoveredBuiltinSeeds()},
		"hoveredtype":    {hoveredTypeSeeds()},
		"hoveredpkg":     {hoveredPackageSeeds()},
		"hoveredcase":    {hoveredCaseSeeds()},
		"hoveredconst":   {hoveredConstSeeds()},
		"typedefed":      {typedefedSeeds()},
		"completed":      {completedSeeds(0)},
		"completeds":     {completedSeeds(1)},
		"completedr":     {completedSeeds(2)},
		"completedl":     {completedSeeds(3)},
		"completedp":     {completedSeeds(4)},
		"completedu":     {completedUnimportedSeeds()},
		"completedm":     {completedMembersSeeds()},
		"implemented":    {implementedSeeds(false)},
		"implacross":     {implementedSeeds(true)},
		"referencedm":    {referencedMethodSeeds(false, false)},
		"referencedma":   {referencedMethodSeeds(true, false)},
		"referencedml":   {referencedMethodSeeds(true, true)},
		"tokened":        {tokenedSeeds(true)},
		"tokenedt":       {tokenedSeeds(false)},
		"sought":         {soughtSeeds(0)},
		"soughtc":        {soughtSeeds(1)},
		"soughtq":        {soughtSeeds(2)},
		"soughtf":        {soughtSeeds(3)},
		"soughtx":        {soughtSeeds(4)},
		"hinted":         {hintedSeeds(0)},
		"hinteda":        {hintedSeeds(1)},
		"hintedb":        {hintedSeeds(2)},
		"hintedc":        {hintedSeeds(3)},
		"hintedx":        {hintedSeeds(4)},
		"renamed":        {renamedSeeds(0)},
		"renamedto":      {renamedSeeds(1)},
		"renamedx":       {renamedSeeds(2)},
		"renamedd":       {renamedSeeds(3)},
		"renamedg":       {renamedGlobalSeeds(0)},
		"renamedgx":      {renamedGlobalSeeds(1)},
		"renamedgu":      {renamedGlobalSeeds(2)},
		"renamedm":       {renamedMethodSeeds(0)},
		"renamedmx":      {renamedMethodSeeds(1)},
		"renamedmb":      {renamedMethodSeeds(2)},
		"renamedmc":      {renamedMethodSeeds(3)},
		"renamedms":      {renamedSatisfiedSeeds()},
		"renamedma":      {renamedAcrossSeeds()},
		"renamedp":       {renamedPackageSeeds()},
		"regrouped":      {regroupedSeeds()},
		"actioned":       {actionedSeeds(0)},
		"actionedn":      {actionedSeeds(1)},
		"actionedt":      {actionedSeeds(2)},
		"resolved":       {resolvedSeeds(0)},
		"resolvedn":      {resolvedSeeds(1)},
		"resolvedx":      {resolvedSeeds(2)},
		"resolvedxa":     {resolvedSeeds(3)},
		"resolvedxb":     {resolvedSeeds(4)},
		"executed":       {executedSeeds(0)},
		"executedn":      {executedSeeds(1)},
		"executedx":      {executedSeeds(2)},
		"executedxa":     {executedSeeds(3)},
		"filled":         {filledSeeds(0)},
		"fillednodes":    {filledSeeds(1)},
		"filledv":        {filledSeeds(2)},
		"swept":          {referencedTokenSeeds(false)},
		"sweptlib":       {referencedTokenSeeds(true)},
	}
}

// sessions records the seeds of the group about, or of every group
// when it names none, and count sessions built at random.
func sessions(out *bufio.Writer, gopls, about string, count int) {
	groups := seedGroups()
	names := []string{"sessions", "settings", "progress", "documents", "folders", "goenv", "loads", "kept", "files", "asked", "taken", "retuned", "landed", "reloaded", "folded", "selected", "symbolled", "formatted", "typed", "highlit", "defined", "referenced", "swept", "sweptlib", "hovered", "hoveredexpr", "hoveredvar", "hoveredfield", "hoveredfunc", "hoveredbuiltin", "hoveredtype", "hoveredpkg", "hoveredcase", "hoveredconst", "typedefed", "implemented", "implacross", "renamed", "renamedto", "renamedx", "renamedd", "renamedg", "renamedgx", "renamedgu", "renamedm", "renamedmx", "renamedmb", "renamedmc", "renamedms", "renamedma", "renamedp", "regrouped", "actioned", "actionedn", "actionedt", "resolved", "resolvedn", "completed", "referencedm", "referencedma", "referencedml", "tokened", "tokenedt", "sought", "soughtc", "soughtq", "soughtf", "soughtx", "hinted", "hinteda", "hintedb", "hintedc", "hintedx"}
	if about != "" {
		if groups[about] == nil {
			panic("no seed sessions about " + about)
		}
		names = []string{about}
	}
	var scripts [][]step
	for _, name := range names {
		for _, seeds := range groups[name] {
			scripts = append(scripts, seeds...)
		}
	}
	rng := rand.New(rand.NewSource(1))
	// One session in four finds a go command, and every other of
	// those gets views from it. Those are drawn from a source of their
	// own, so that the others stay as they were.
	tools := rand.New(rand.NewSource(2))
	// One in eight has files in views, and one in eight folders that
	// come and go and settings that change.
	inViews := rand.New(rand.NewSource(3))
	moves := rand.New(rand.NewSource(4))
	// One in eight has a go command that lists packages. With the
	// group landed named, all have.
	landed := rand.New(rand.NewSource(5))
	// With the group folded named, all ask for folding ranges.
	folds := rand.New(rand.NewSource(6))
	// With the group selected named, all ask for selection ranges.
	selections := rand.New(rand.NewSource(7))
	// With the group symbolled named, all ask for document symbols.
	symbolled := rand.New(rand.NewSource(8))
	// With the group formatted named, all ask for formatting.
	formatted := rand.New(rand.NewSource(9))
	// With the group typed named, all have packages whose types
	// gopls checks.
	typed := rand.New(rand.NewSource(10))
	// With the group highlit named, all ask for highlights.
	highlit := rand.New(rand.NewSource(11))
	// With the group defined named, all ask for definitions.
	defined := rand.New(rand.NewSource(12))
	// With the group referenced named, all ask for references.
	referenced := rand.New(rand.NewSource(13))
	// With the group hovered named, all ask for hovers.
	hovered := rand.New(rand.NewSource(14))
	// With the group typedefed named, all ask for type definitions.
	typedefed := rand.New(rand.NewSource(15))
	// With the group implemented named, all ask for implementations.
	implemented := rand.New(rand.NewSource(16))
	// With the group renamed named, all ask to rename or whether they
	// can.
	renamed := rand.New(rand.NewSource(17))
	// With the group regrouped named, open files make gopls want
	// views of their own.
	regrouped := rand.New(rand.NewSource(18))
	// With the group actioned named, all ask for code actions.
	actioned := rand.New(rand.NewSource(19))
	// With the group resolved named, all resolve code actions.
	resolved := rand.New(rand.NewSource(20))
	// With the group executed named, all run commands.
	executed := rand.New(rand.NewSource(21))
	// With the group filled named, all ask to fill switches.
	filled := rand.New(rand.NewSource(22))
	// With the group completed named, all ask for completions.
	completed := rand.New(rand.NewSource(23))
	// With the group referencedm named, all ask for references with
	// methods in the files.
	referencedm := rand.New(rand.NewSource(22))
	// With the group tokened named, all ask for semantic tokens.
	tokened := rand.New(rand.NewSource(24))
	// With the group sought named, all ask for workspace symbols.
	sought := rand.New(rand.NewSource(25))
	// With the group hinted named, all ask for inlay hints.
	hinted := rand.New(rand.NewSource(26))
	for n := 0; n < count; n++ {
		script := randomSession(rng)
		kind := n % 8
		if about == "landed" {
			kind = 6
		}
		if about == "folded" {
			kind = 8
		}
		if about == "selected" {
			kind = 9
		}
		if about == "symbolled" {
			kind = 10
		}
		if about == "formatted" {
			kind = 11
		}
		if about == "typed" {
			kind = 12
		}
		if about == "highlit" {
			kind = 13
		}
		if about == "defined" {
			kind = 14
		}
		if about == "referenced" {
			kind = 15
		}
		if about == "hovered" {
			kind = 16
		}
		if about == "typedefed" {
			kind = 17
		}
		if about == "implemented" {
			kind = 18
		}
		if about == "renamed" {
			kind = 19
		}
		if about == "regrouped" {
			kind = 20
		}
		if about == "actioned" {
			kind = 21
		}
		if about == "resolved" {
			kind = 22
		}
		if about == "executed" {
			kind = 23
		}
		if about == "referencedm" {
			kind = 24
		}
		if about == "filled" {
			kind = 27
		}
		if about == "completed" {
			kind = 25
		}
		if about == "tokened" {
			kind = 26
		}
		if about == "sought" {
			kind = 28
		}
		if about == "hinted" {
			kind = 29
		}
		switch kind {
		case 1:
			script = movedSession(moves)
		case 3:
			script = append(randomStart(tools), script...)
		case 5:
			script = fileSession(inViews, false)
		case 6:
			script = landedSession(landed)
		case 7:
			script = loadSession(tools)
		case 8:
			script = foldedSession(folds)
		case 9:
			script = selectedSession(selections)
		case 10:
			script = symbolledSession(symbolled)
		case 11:
			script = formattedSession(formatted)
		case 12:
			script = typedSession(typed)
		case 13:
			script = highlitSession(highlit)
		case 14:
			script = definedSession(defined, "textDocument/definition")
		case 17:
			script = definedSession(typedefed, "textDocument/typeDefinition")
		case 18:
			script = definedSession(implemented, "textDocument/implementation")
		case 19:
			script = definedSession(renamed, "textDocument/rename")
		case 20:
			script = fileSession(regrouped, true)
		case 21:
			script = definedSession(actioned, "textDocument/codeAction")
		case 22:
			script = definedSession(resolved, "codeAction/resolve")
		case 23:
			script = definedSession(executed, "workspace/executeCommand")
		case 27:
			script = definedSession(filled, fillMethod)
		case 25:
			script = completedSession(completed)
		case 24:
			script = definedSession(referencedm, "textDocument/references")
		case 26:
			script = definedSession(tokened, tokensMethod)
		case 28:
			script = definedSession(sought, soughtMethod)
		case 29:
			script = definedSession(hinted, hintMethod)
		case 15:
			script = referencedSession(referenced)
		case 16:
			script = hoveredSession(hovered)
		}
		scripts = append(scripts, script)
	}
	dir, err := os.MkdirTemp("", "rgopls-sessions")
	if err != nil {
		panic(err)
	}
	defer os.RemoveAll(dir)
	records := make([]session, len(scripts))
	var wg sync.WaitGroup
	next := make(chan int)
	for worker := 0; worker < 8; worker++ {
		wg.Add(1)
		go func() {
			defer wg.Done()
			for i := range next {
				records[i] = record(gopls, dir, scripts[i])
			}
		}()
	}
	for i := range scripts {
		next <- i
	}
	close(next)
	wg.Wait()
	for _, s := range records {
		fmt.Fprintf(out, "%s\t%s\n", strconv.Quote(s.input()), strconv.Quote(s.answer()))
	}
}
