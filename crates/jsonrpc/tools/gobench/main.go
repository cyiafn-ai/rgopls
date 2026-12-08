// Command gobench times Go's jsonrpc2 on the cases of examples/bench.rs and
// prints the same lines, through the Go twin of the stopwatch crate.
//
//	(cd crates/jsonrpc/tools/gobench && GOTOOLCHAIN=go1.27.0 go run .)
//
// A decode case is DecodeMessage, a read case is the header stream's Read
// on 64 framed messages, and an encode case is the header stream's Write.
// The serve case is a connection whose handler answers 64 hover requests,
// and the queue case is the same behind gopls's protocol.Handlers, which
// run the handler off the goroutine that reads.
package main

import (
	"bytes"
	"context"
	"encoding/json"
	"fmt"
	"net"
	"strings"
	"sync"

	"golang.org/x/tools/gopls/internal/protocol"
	"golang.org/x/tools/internal/jsonrpc2"
	"rgopls.local/stopwatch"
)

// hover is the message of the same name in examples/bench.rs.
const hover = `{"jsonrpc":"2.0","id":2,"method":"textDocument/hover","params":{"textDocument":{"uri":"file:///w/a.go"},"position":{"line":2,"character":5}}}`

// hovered is the result of the same name in examples/bench.rs.
const hovered = `{"contents":{"kind":"markdown","value":"` + "```go\\nfunc F(x int) string\\n```" + `"},"range":{"start":{"line":2,"character":5},"end":{"line":2,"character":6}}}`

// change is the message of the same name in examples/bench.rs.
func change() string {
	var source strings.Builder
	source.WriteString("package a\n\nimport \"fmt\"\n\n")
	for index := range 1500 {
		fmt.Fprintf(&source, "func F%d(x int) string {\n", index)
		fmt.Fprintf(&source, "\treturn fmt.Sprintf(\"%%d: %%q\", x, \"v%d\")\n}\n\n", index)
	}
	quoted, err := json.Marshal(source.String())
	if err != nil {
		panic(err)
	}
	return `{"jsonrpc":"2.0","method":"textDocument/didChange","params":{"textDocument":{"uri":"file:///w/a.go","version":7},"contentChanges":[{"text":` + string(quoted) + "}]}}"
}

// list is the message of the same name in examples/bench.rs.
func list() string {
	var text strings.Builder
	text.WriteString(`{"jsonrpc":"2.0","id":9,"result":{"isIncomplete":true,"items":[`)
	for index := range 500 {
		if index > 0 {
			text.WriteByte(',')
		}
		fmt.Fprintf(&text, `{"label":"Name%d","kind":3,"detail":"func(x int) string","sortText":"%05d","filterText":"Name%d","insertTextFormat":2,"textEdit":{"range":{"start":{"line":10,"character":4},"end":{"line":10,"character":8}},"newText":"Name%d(${1:x})"}}`, index, index, index, index)
	}
	text.WriteString("]}}")
	return text.String()
}

// payload is the JSON text that msg carries: its parameters or its result.
func payload(msg jsonrpc2.Message) json.RawMessage {
	switch m := msg.(type) {
	case *jsonrpc2.Call:
		return m.Params()
	case *jsonrpc2.Notification:
		return m.Params()
	case *jsonrpc2.Response:
		return m.Result()
	}
	return nil
}

// conn is a connection that reads from memory and forgets what is written.
type conn struct {
	*bytes.Reader
	net.Conn
}

func (c *conn) Read(p []byte) (int, error)  { return c.Reader.Read(p) }
func (c *conn) Write(p []byte) (int, error) { return len(p), nil }
func (c *conn) Close() error                { return nil }

func measure(name, text string) {
	ctx := context.Background()
	body := []byte(text)
	stopwatch.Report("decode/"+name, func() int {
		msg, err := jsonrpc2.DecodeMessage(body)
		if err != nil {
			return 0
		}
		return len(payload(msg))
	})
	framed := fmt.Sprintf("Content-Length: %d\r\n\r\n%s", len(text), text)
	stream := []byte(strings.Repeat(framed, 64))
	stopwatch.Report("read/"+name, func() int {
		reader := jsonrpc2.NewHeaderStream(&conn{Reader: bytes.NewReader(stream)})
		messages := 0
		for {
			if _, _, err := reader.Read(ctx); err != nil {
				return messages
			}
			messages++
		}
	})
	msg, err := jsonrpc2.DecodeMessage(body)
	if err != nil {
		panic(err)
	}
	writer := jsonrpc2.NewHeaderStream(&conn{})
	stopwatch.Report("encode/"+name, func() int {
		n, err := writer.Write(ctx, msg)
		if err != nil {
			return 0
		}
		return int(n)
	})
}

// serve times a connection that answers a stream of hover requests.
func serve() {
	ctx := context.Background()
	framed := fmt.Sprintf("Content-Length: %d\r\n\r\n%s", len(hover), hover)
	stream := []byte(strings.Repeat(framed, 64))
	result := json.RawMessage(hovered)
	stopwatch.Report("serve/hover", func() int {
		requests := 0
		c := jsonrpc2.NewConn(jsonrpc2.NewHeaderStream(&conn{Reader: bytes.NewReader(stream)}))
		c.Go(ctx, func(ctx context.Context, reply jsonrpc2.Replier, req jsonrpc2.Request) error {
			requests++
			return reply(ctx, result, nil)
		})
		<-c.Done()
		return requests
	})
}

// queue times a connection that answers a stream of hover requests
// behind the handlers gopls puts around its server.
func queue() {
	ctx := context.Background()
	framed := fmt.Sprintf("Content-Length: %d\r\n\r\n%s", len(hover), hover)
	stream := []byte(strings.Repeat(framed, 64))
	result := json.RawMessage(hovered)
	stopwatch.Report("queue/hover", func() int {
		var answered sync.WaitGroup
		answered.Add(64)
		c := jsonrpc2.NewConn(jsonrpc2.NewHeaderStream(&conn{Reader: bytes.NewReader(stream)}))
		c.Go(ctx, protocol.Handlers(func(ctx context.Context, reply jsonrpc2.Replier, req jsonrpc2.Request) error {
			defer answered.Done()
			return reply(ctx, result, nil)
		}))
		<-c.Done()
		answered.Wait()
		return 64
	})
}

func main() {
	measure("hover", hover)
	serve()
	queue()
	measure("change", change())
	measure("list", list())
}
