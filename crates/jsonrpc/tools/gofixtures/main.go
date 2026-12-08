// Command gofixtures records what golang.org/x/tools/internal/jsonrpc2, the
// package gopls reads and writes its messages with, makes of many messages
// and many streams of framed messages, for the tests in src/tests to
// compare with.
//
// Without a flag it records messages, for src/tests/messages.rs:
//
//	(cd crates/jsonrpc/tools/gofixtures && GOTOOLCHAIN=go1.27.0 go run . > /tmp/rpcmessages.tsv)
//	JSONRPC_MESSAGES=/tmp/rpcmessages.tsv cargo test --release -p jsonrpc messages
//
// With -frames it records streams, for src/tests/frames.rs:
//
//	(cd crates/jsonrpc/tools/gofixtures && GOTOOLCHAIN=go1.27.0 go run . -frames > /tmp/rpcframes.tsv)
//	JSONRPC_FRAMES=/tmp/rpcframes.tsv cargo test --release -p jsonrpc frames
//
// The inputs are the seeds of the mode, objects built at random from the
// member names and values a message can have, and all of those after a few
// random edits. With -seeds they are the seeds alone, which is how the
// files the gate compares with are made:
//
//	(cd crates/jsonrpc/tools/gofixtures && GOTOOLCHAIN=go1.27.0 go run . -seeds \
//	    > ../../src/tests/messages.tsv && GOTOOLCHAIN=go1.27.0 go run . -frames -seeds \
//	    > ../../src/tests/frames.tsv)
//
// A record is the input and Go's answer, each quoted by strconv.Quote.
//
// The answer for a message is "error" and the error text, or the kind of
// message with its parts and then the bytes json.Marshal writes for it.
// Those bytes are "-" when the message holds a parameter, result or error
// data that json.Marshal would rewrite, because this crate copies them as
// they are.
//
// The answer for a stream has one line for each message read, and then the
// error that ended the reading.
//
// With -talks it records scripted exchanges over a connection, for
// src/tests/talks.rs. talk.go says what a script is. The inputs are the
// seeds and 40,000 scripts built at random:
//
//	(cd crates/jsonrpc/tools/gofixtures && GOTOOLCHAIN=go1.27.0 go run . -talks > /tmp/rpctalks.tsv)
//	JSONRPC_TALKS=/tmp/rpctalks.tsv cargo test --release -p jsonrpc talks
//
// The answer for a script is the bytes the end under test sent, a line for
// each of its calls with how it ended, and the error that ended the
// connection.
//
// With -queues it records scripts for a server end behind the handlers
// gopls puts around its server, for src/tests/queues.rs. queue.go says
// what a script is. The inputs are the seeds and 40,000 scripts built at
// random:
//
//	(cd crates/jsonrpc/tools/gofixtures && GOTOOLCHAIN=go1.27.0 go run . -queues > /tmp/rpcqueues.tsv)
//	JSONRPC_QUEUES=/tmp/rpcqueues.tsv cargo test --release -p jsonrpc queues
//
// The answer for a script is the bytes the end sent, where each of its
// requests is when the script is over, and the error that ended the
// connection, or - if it still reads.
package main

import (
	"bufio"
	"bytes"
	"context"
	"encoding/json"
	"flag"
	"fmt"
	"math/rand"
	"net"
	"os"
	"strconv"
	"strings"
	"unicode/utf8"

	"golang.org/x/tools/internal/jsonrpc2"
)

var messageSeeds = []string{
	`{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"processId":null,"rootUri":"file:///w","capabilities":{}}}`,
	`{"jsonrpc":"2.0","method":"initialized","params":{}}`,
	`{"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":"file:///w/a.go","languageId":"go","version":1,"text":"package a\n\nfunc F() {}\n"}}}`,
	`{"jsonrpc":"2.0","id":2,"method":"textDocument/hover","params":{"textDocument":{"uri":"file:///w/a.go"},"position":{"line":2,"character":5}}}`,
	`{"jsonrpc":"2.0","id":"abc","method":"shutdown"}`,
	`{"jsonrpc":"2.0","method":"exit"}`,
	`{"jsonrpc":"2.0","method":"$/cancelRequest","params":{"id":2}}`,
	`{"jsonrpc":"2.0","id":2,"result":{"contents":{"kind":"markdown","value":"func F()"},"range":{"start":{"line":2,"character":5},"end":{"line":2,"character":6}}}}`,
	`{"jsonrpc":"2.0","id":3,"result":null}`,
	`{"jsonrpc":"2.0","id":4,"error":{"code":-32601,"message":"JSON RPC method not found: x"}}`,
	`{"jsonrpc":"2.0","id":5,"error":{"code":-32602,"message":"bad","data":{"why":[1,2]}}}`,
	`{"jsonrpc":"2.0","method":"m","params":null,"id":1}`,
	`{"jsonrpc":"2.0","method":"m","params":  [1, 2.0 ] ,"id":"x"}`,
	`{"jsonrpc":"2.0","METHOD":"m","Id":null}`,
	`{"jsonrpc":"2.0","id":1,"id":null,"method":"m"}`,
	`{"jsonrpc":"2.0","id":"","result":null}`,
	`{"jsonrpc":"2.0","id":1.5,"result":null}`,
	`{"jsonrpc":"2.0","id":1e2,"result":null}`,
	`{"jsonrpc":"2.0","id":1.0,"result":null}`,
	`{"jsonrpc":"2.0","id":true,"result":null}`,
	`{"jsonrpc":"2.0","id":{},"id":1,"result":null}`,
	`{"jsonrpc":"1.0","id":1,"result":null}`,
	`{"jsonrpc":null,"id":1,"result":null}`,
	`{"jsonrpc":2,"id":1,"result":null}`,
	`{"jsonrpc":true}`, `{"jsonrpc":[]}`, `{"jsonrpc":{}}`, `{"jsonrpc":"2.0"}`,
	`{"jsonrpc":"2.0","jsonrpc":"2.1"}`,
	"{\"jsonrpc\":\"2.\xff\"}",
	`{"id":1,"result":null}`, `{"id":1,"result":1,"result":null}`, `{"id":1}`,
	`{"id":1,"error":null}`, `{"id":1,"error":{}}`,
	`{"id":1,"error":{"CODE":5,"message":"m","data":null},"result":7}`,
	`{"id":1,"error":{"code":5.5,"message":3}}`,
	`{"id":1,"error":5}`, `{"id":1,"error":[]}`, `{"id":1,"error":"s"}`, `{"id":1,"error":true}`,
	`{"id":1,"error":{"code":1},"error":{"message":"m"}}`,
	`{"id":1,"error":{"code":1},"error":null}`,
	`{"id":1,"error":{"code":1,"data":null}}`,
	`{"id":1,"error":{"code":1,"data":[1, 2]}}`,
	`{"id":1,"error":{"code":1,"data":[1,2],"data":null}}`,
	`{"id":1,"error":{"code":"x"}}`, `{"id":1,"error":{"code":true}}`, `{"id":1,"error":{"code":[]}}`,
	`{"id":1,"error":{"code":{}}}`,
	`{"id":1,"error":{"code":9223372036854775807}}`,
	`{"id":1,"error":{"code":9223372036854775808}}`,
	`{"id":1,"error":{"code":-9223372036854775808}}`,
	`{"id":1,"error":{"code":1e2}}`, `{"id":1,"error":{"code":1.50}}`,
	`{"id":1,"error":{"code":null,"message":null}}`,
	`{"id":1,"error":{"code":-0}}`,
	`{"id":1,"error":{"code":5,"message":"a","code":null,"message":null}}`,
	`{"id":1,"error":{"code":5,"message":"a"},"error":{"code":null,"message":null,"data":[]}}`,
	`{"id":1,"error":{"message":[]}}`, `{"id":1,"error":{"message":{}}}`, `{"id":1,"error":{"message":false}}`,
	`{"id":1,"error":{"message":"a\"b\\c\u00e9"}}`,
	"{\"id\":1,\"error\":{\"message\":\"a\xffb\"}}",
	`{"error":{"code":"x","message":1}}`, `{"error":{"message":1,"code":"x"}}`,
	`{"error":{"code":1.5},"method":1}`,
	`{"id":1,"Error":{"MESSAGE":"u","Data":3},"RESULT":4}`,
	`{"method":5,"id":"a"}`, `{"method":null,"id":"a"}`, `{"method":"","id":"a"}`, `{"method":"x"}`,
	`{"method":[],"method":"x"}`, `{"method":{},"id":true}`, `{"method":true}`,
	`{"method":"a","method":null}`, `{"method":"a","method":""}`,
	`{"method":5,"jsonrpc":"3"}`, `{"jsonrpc":"3","method":5}`, `{"method":5,"id":{}}`,
	`{"method":5,"a":}`, `{"jsonrpc":"3","a":}`,
	"{\"method\":\"a\xff\"}", "{\"id\":\"a\xff\"}",
	"{\"\xc4\xb1d\":1,\"method\":\"K\"}",
	"{\"j\xc5\xbfonrpc\":\"3\",\"id\":1}", "{\"param\xc5\xbf\":[1],\"method\":\"m\"}",
	"{\"re\xc5\xbfult\":[1],\"id\":2}", "{\"id\":2,\"error\":{\"me\xc5\xbf\xc5\xbfage\":\"m\"}}",
	"{\"\xe2\x84\xaa\":1,\"id\":1}",
	`{"JSONRPC":"3","id":1}`, `{"me_thod":"x"}`, `{"me-thod":"x"}`, `{"method ":"x"}`, `{"":1,"id":1}`,
	`{"\u006dethod":"x"}`, `{"method":"\u0078\ud83d\ude00\ud800"}`,
	`{"method":"a","jsonrpc":"2.0","params":{"a":1,"a":2}}`,
	`{"method":"m","params":"<\u2028>&"}`, "{\"method\":\"m\",\"params\":\"<\xe2\x80\xa8>\"}", `{"method":"m<>&"}`,
	`{"id":1,"result":{"a":1e999}}`, `{"id":1,"result": "x" }`,
	"{\"id\":1,\"result\":\"\xff\"}", "{\"method\":\"m\",\"params\":\"\xc3\xa9\"}",
	`{"id":9223372036854775807}`, `{"id":9223372036854775808}`, `{"id":-9223372036854775808}`,
	`{"id":-9223372036854775809}`, `{"id":-0}`, `{"id":-0.0}`, `{"id":0}`, `{"id":01}`, `{"id":"1"}`,
	`{"id":"a","id":2}`, `{"id":2,"id":"a"}`, `{"id":2,"id":""}`, `{"id":[]}`, `{"id":null}`,
	`{"id":null,"method":"m"}`, `{"id":"\u00e9\ud800"}`, `{"id":"a\nb"}`, `{"id":false}`,
	`{"id":1,"Error":{"CODE":"x"}}`, `{"id":1,"ERROR":{"Message":1}}`, `{"\u004dethod":1}`, `{"ERROR":true}`,
	"{\"id\":1,\"error\":{\"me\xc5\xbf\xc5\xbfage\":1}}", `{"id":1,"error":{"me\u017f\u017fage":1}}`,
	`{"Error":1,"error":{"code":"x"}}`, `{"error":{"code":1},"ERROR":{"Code":1.5}}`, `{"error":{"CODE":[]}}`,
	`{}`, `null`, `[1]`, `[]`, `5`, `-1.5e3`, `"s"`, `true`, `false`, `nul`, `{"a":}`, ``, ` `,
	` {"method":"a"} `, `{"id":1} x`, "\xef\xbb\xbf{\"id\":1}", `{"id":1}{"id":2}`,
	"\t{\r\n\"id\" : 1 , \"result\" : [ ] }\n",
}

var names = []string{
	"jsonrpc", "id", "method", "params", "result", "error", "code", "message", "data",
	"JSONRPC", "ID", "Method", "PARAMS", "Result", "ERROR", "Code", "Message", "DATA",
	"j\xc5\xbfonrpc", "param\xc5\xbf", "re\xc5\xbfult", "me\xc5\xbf\xc5\xbfage", "\xc4\xb1d", "x", "",
}

var values = []string{
	"null", "true", "false", "0", "-0", "1", "43", "-7", "1.5", "1e2", "1.0", "-0.0",
	"9223372036854775807", "9223372036854775808", "-9223372036854775808", "1e999",
	`""`, `"2.0"`, `"1.0"`, `"m"`, `"a/b"`, `"<&>"`, "\"\xff\"", `"\u00e9"`, `"\ud800"`, "\"\xc3\xa9\"",
	"[]", "[1,2]", "{}", `{"a":1}`, `{"code":1}`, `{"code":2,"message":"m"}`,
	`{"message":"m","data":[1]}`, `{"code":1.5}`, `{"message":1}`, `{"code":"x"}`,
	`{"CODE":3,"Message":"n","Data":null}`, `{"code":1,"code":null,"message":"a","message":"b"}`,
	`{"data":{"data":1}}`, `{"code":-32700,"message":"JSON RPC parse error","data":"x"}`,
}

var frameSeeds = []string{
	"Content-Length: 31\r\n\r\n{\"jsonrpc\":\"2.0\",\"method\":\"m1\"}Content-Length: 30\r\n\r\n{\"jsonrpc\":\"2.0\",\"id\":1,\"r\":2}",
	"Content-Length: 8\r\nContent-Type: application/vscode-jsonrpc; charset=utf-8\r\n\r\n{\"id\":1}",
	"Content-Type: x\r\nContent-Length: 8\r\n\r\n{\"id\":1}",
	"Content-Length: 8\n\n{\"id\":1}", "Content-Length:8\r\n\r\n{\"id\":1}",
	"Content-Length:   8  \r\n\r\n{\"id\":1}", "  Content-Length: 8\r\n\r\n{\"id\":1}",
	"Content-Length : 8\r\n\r\n{\"id\":1}", "content-length: 8\r\n\r\n{\"id\":1}",
	"Content-Length: +8\r\n\r\n{\"id\":1}", "Content-Length: 08\r\n\r\n{\"id\":1}",
	"Content-Length: -8\r\n\r\n{\"id\":1}", "Content-Length: 0\r\n\r\n{\"id\":1}",
	"Content-Length: -0\r\n\r\n{\"id\":1}", "Content-Length: 8_0\r\n\r\n{\"id\":1}",
	"Content-Length: 0x8\r\n\r\n{\"id\":1}", "Content-Length: 8.0\r\n\r\n{\"id\":1}",
	"Content-Length: \r\n\r\n{\"id\":1}", "Content-Length: +\r\n\r\n{\"id\":1}",
	"Content-Length: ++8\r\n\r\n{\"id\":1}", "Content-Length: +-8\r\n\r\n{\"id\":1}",
	"Content-Length: --8\r\n\r\n{\"id\":1}", "Content-Length: 8+\r\n\r\n{\"id\":1}",
	"Content-Length: 2147483647\r\n\r\n{\"id\":1}", "Content-Length: 2147483648\r\n\r\n{\"id\":1}",
	"Content-Length: 99999999999999999999\r\n\r\n{\"id\":1}",
	"Content-Length: 8: 9\r\n\r\n{\"id\":1}", "Content-Length: 8 9\r\n\r\n{\"id\":1}",
	"Content-Length: 9\r\nContent-Length: 8\r\n\r\n{\"id\":1}",
	"Content-Length: 8\r\nContent-Length: 0\r\n\r\n{\"id\":1}",
	"Content-Length: 8\r\nContent-Length: x\r\n\r\n{\"id\":1}",
	"Content-Length: 8\r\nnonsense\r\n\r\n{\"id\":1}", "nonsense \"q\" \xff\r\n\r\n",
	"Content-Length: 8\r\n: x\r\n\r\n{\"id\":1}", ":\r\n\r\n",
	"\r\nContent-Length: 8\r\n\r\n{\"id\":1}", "\r\n", "\n", " \t \n", "\xc2\x85\n", "\xc2\xa0 \r\n",
	"Content-Length: 8\xc2\xa0\r\n\r\n{\"id\":1}", "\xc2\x85Content-Length: \xe2\x80\x838\r\n\r\n{\"id\":1}",
	"Content-Length: 8\r\n\xe3\x80\x80\r\n{\"id\":1}", "Content-Length: 8\xff\r\n\r\n{\"id\":1}",
	"", "Content-Length: 8", "Content-Length: 8\r\n", "Content-Length: 8\r\n\r\n",
	"nonsense", "Content-Length: x", "Content-Length: 8\r\nnonsense", "Content-Length: 8\r\n\r\n{\"id\":1}nonsense", " ",
	"Content-Length: 8\r\n\r\n{\"id\"", "Content-Length: 9\r\n\r\n{\"id\":1}",
	"Content-Length: 7\r\n\r\n{\"id\":1}", "Content-Length: 8\r\n\r\n{\"id\":1}\r\n",
	"Content-Length: 2\r\n\r\n{}", "Content-Length: 4\r\n\r\nnull", "Content-Length: 3\r\n\r\n[1]",
	"Content-Length: 21\r\n\r\n{\"id\":1,\"jsonrpc\":2}Content-Length: 8\r\n\r\n{\"id\":1}",
	"Content-Length: 8\r\n\r\n{\"id\":1}Content-Length: 8\r\r\n\r\r\n{\"id\":2}",
	"Content-Length: 8\r\n\r\n{\"id\":1}\r\n\r\nContent-Length: 8\r\n\r\n{\"id\":2}",
	"Content-Length: 10\r\n\r\n{\"id\":\"\r\n\"}", "Content-Length: 12\r\n\r\n{\"id\":\"\\r\\n\"}",
}

func main() {
	frames := flag.Bool("frames", false, "record streams of framed messages instead of messages")
	talks := flag.Bool("talks", false, "record scripted exchanges over a connection instead of messages")
	queues := flag.Bool("queues", false, "record scripts for the queue of requests instead of messages")
	only := flag.Bool("seeds", false, "record the seeds alone")
	flag.Parse()
	seeds, answer, alphabet := messageSeeds, describe, "{}[]\",:\\ \n0123456789.-+eEtrufalsnidmhodpcg\x00\xff\xc5\xbfu"
	if *frames {
		seeds, answer, alphabet = frameSeeds, stream, "\r\n: \t+-0123456789Content-Length{}\"id,x\xc2\x85\xa0\xff"
	}
	if *talks {
		seeds, answer = talkSeeds, talk
	}
	if *queues {
		seeds, answer = queueSeeds, queue
	}
	out := bufio.NewWriter(os.Stdout)
	defer out.Flush()
	emit := func(in []byte) {
		fmt.Fprintf(out, "%s\t%s\n", strconv.Quote(string(in)), strconv.Quote(answer(in)))
	}
	for _, seed := range seeds {
		emit([]byte(seed))
	}
	if *only {
		return
	}
	rng := rand.New(rand.NewSource(1))
	for n := 0; *talks && n < 40000; n++ {
		emit([]byte(script(rng)))
	}
	for n := 0; *queues && n < 40000; n++ {
		emit([]byte(queueScript(rng)))
	}
	for round := 0; !*talks && !*queues && round < 400; round++ {
		for _, seed := range seeds {
			emit(mutate(rng, []byte(seed), alphabet))
		}
		if *frames {
			for i := 0; i < 80; i++ {
				emit(mutate(rng, framed(rng), alphabet))
			}
			emit(framed(rng))
			continue
		}
		for i := 0; i < 60; i++ {
			built := []byte(build(rng))
			emit(built)
			emit(mutate(rng, built, alphabet))
		}
	}
}

// mutate makes one to three random edits to text.
func mutate(rng *rand.Rand, text []byte, alphabet string) []byte {
	m := append([]byte(nil), text...)
	for k := rng.Intn(3); k >= 0 && len(m) > 0; k-- {
		pos := rng.Intn(len(m))
		letter := alphabet[rng.Intn(len(alphabet))]
		switch rng.Intn(5) {
		case 0:
			m[pos] = letter
		case 1:
			m = append(m[:pos], m[pos+1:]...)
		case 2:
			m = append(m[:pos], append([]byte{letter}, m[pos:]...)...)
		case 3:
			m = m[:pos]
		case 4:
			value := values[rng.Intn(len(values))]
			m = append(m[:pos], append([]byte(value), m[pos:]...)...)
		}
	}
	return m
}

// fitting holds, for each of the first nine names, the values that mostly
// suit it.
var fitting = [][]string{
	{`"2.0"`}, {"1", "43", "-7", `"a/b"`, `"m"`, "0", `""`, "null"}, {`"m"`, `"a/b"`, `""`, "null"},
	{"[1,2]", `{"a":1}`, "null", `"<&>"`, "1.0"}, {"[1,2]", `{"a":1}`, "null", "true", "1e2"},
	{`{"code":2,"message":"m"}`, `{"message":"m","data":[1]}`, "null", "{}", `{"CODE":3,"Message":"n","Data":null}`},
	{"1", "-7", "0"}, {`"m"`, `""`}, {"[1,2]", "null"},
}

// build writes an object with up to five members drawn from the names and
// values a message can have. Most members get a value that suits the name.
func build(rng *rand.Rand) string {
	var b strings.Builder
	b.WriteByte('{')
	for i, n := 0, rng.Intn(6); i < n; i++ {
		if i > 0 {
			b.WriteByte(',')
		}
		// The first six names are the members of a message.
		at := rng.Intn(6)
		name, value := names[at], fitting[at][rng.Intn(len(fitting[at]))]
		if rng.Intn(8) == 0 {
			name = names[rng.Intn(len(names))]
		}
		if rng.Intn(8) == 0 {
			value = values[rng.Intn(len(values))]
		}
		fmt.Fprintf(&b, "\"%s\":%s", name, value)
	}
	b.WriteByte('}')
	return b.String()
}

// framed writes one to three messages, each behind a header. Most are
// among the first eleven seeds, which are messages an editor or gopls
// sends, and the rest are built.
func framed(rng *rand.Rand) []byte {
	var b bytes.Buffer
	for n := rng.Intn(3); n >= 0; n-- {
		body := messageSeeds[rng.Intn(11)]
		if rng.Intn(4) == 0 {
			body = build(rng)
		}
		fmt.Fprintf(&b, "Content-Length: %d\r\n\r\n%s", len(body), body)
	}
	return b.Bytes()
}

// describe is the answer for one message.
func describe(in []byte) string {
	msg, err := jsonrpc2.DecodeMessage(in)
	if err != nil {
		return "error " + strconv.Quote(err.Error())
	}
	answer, written := parts(msg)
	data, err := json.Marshal(msg)
	if err != nil {
		panic(err)
	}
	for _, raw := range written {
		if !asWritten(raw) {
			return answer + " -"
		}
	}
	return answer + " " + strconv.Quote(string(data))
}

// parts writes the kind of msg and what it holds, and returns with it the
// JSON texts that json.Marshal writes when it writes msg.
func parts(msg jsonrpc2.Message) (string, []json.RawMessage) {
	var b strings.Builder
	switch m := msg.(type) {
	case *jsonrpc2.Call:
		fmt.Fprintf(&b, "call %q %q %q", m.ID(), m.Method(), []byte(m.Params()))
		return b.String(), []json.RawMessage{m.Params()}
	case *jsonrpc2.Notification:
		fmt.Fprintf(&b, "notify %q %q", m.Method(), []byte(m.Params()))
		return b.String(), []json.RawMessage{m.Params()}
	case *jsonrpc2.Response:
		fmt.Fprintf(&b, "response %q %q", m.ID(), []byte(m.Result()))
		if m.Err() == nil {
			return b.String() + " nil", []json.RawMessage{m.Result()}
		}
		wire := m.Err().(*jsonrpc2.WireError)
		fmt.Fprintf(&b, " %d %q", wire.Code, wire.Message)
		if wire.Data == nil {
			return b.String() + " nil", nil
		}
		fmt.Fprintf(&b, " %q", []byte(*wire.Data))
		return b.String(), []json.RawMessage{*wire.Data}
	}
	panic("not a message")
}

// asWritten reports whether json.Marshal copies raw without a change.
func asWritten(raw json.RawMessage) bool {
	if len(raw) == 0 {
		return true
	}
	data, err := json.Marshal(raw)
	return err == nil && bytes.Equal(data, raw) && utf8.Valid(raw)
}

// stream is the answer for a stream of framed messages.
func stream(in []byte) string {
	reader := jsonrpc2.NewHeaderStream(&conn{Reader: bytes.NewReader(in)})
	var b strings.Builder
	for {
		msg, _, err := reader.Read(context.Background())
		if err != nil {
			fmt.Fprintf(&b, "error %q", err.Error())
			return b.String()
		}
		answer, _ := parts(msg)
		fmt.Fprintf(&b, "%s\n", answer)
	}
}

// conn is a connection that reads from memory.
type conn struct {
	*bytes.Reader
	net.Conn
}

func (c *conn) Read(p []byte) (int, error) { return c.Reader.Read(p) }
