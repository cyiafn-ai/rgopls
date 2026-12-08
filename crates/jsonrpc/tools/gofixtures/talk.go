package main

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"math/rand"
	"net"
	"strconv"
	"strings"
	"sync"

	"golang.org/x/tools/internal/jsonrpc2"
)

// bs is a backslash, for the escapes in JSON that must reach a script as
// they are.
const bs = "\\"

// talkSeeds are scripts for one end of a connection, one step a line:
//
//	call METHOD [PARAMS]    this end calls the other and waits
//	notify METHOD [PARAMS]  this end notifies the other
//	in BODY                 a framed message with this body arrives
//	raw "BYTES"             these bytes arrive, and then the end of input
//
// A request that arrives is answered by its method: see answer.
var talkSeeds = []string{
	`call a`,
	`call a 1` + "\n" + `in {"jsonrpc":"2.0","id":1,"result":true}`,
	`call a [1,"x"]` + "\n" + `call b {"k":null}` + "\n" + `in {"jsonrpc":"2.0","id":2,"result":{"r":[]}}` + "\n" + `in {"jsonrpc":"2.0","id":1,"result":"first"}`,
	`call a` + "\n" + `in {"jsonrpc":"2.0","id":1,"error":{"code":-32601,"message":"no a","data":[1]}}`,
	`call a` + "\n" + `in {"jsonrpc":"2.0","id":1,"result":1,"error":{"code":3,"message":"both"}}`,
	`call a` + "\n" + `in {"jsonrpc":"2.0","id":1}`,
	`call a` + "\n" + `in {"jsonrpc":"2.0","id":1,"result":null}`,
	`call a` + "\n" + `in {"jsonrpc":"2.0","id":"1","result":1}`,
	`call a` + "\n" + `in {"jsonrpc":"2.0","id":2,"result":1}` + "\n" + `call b` + "\n" + `in {"jsonrpc":"2.0","id":2,"result":2}`,
	`call a` + "\n" + `in {"jsonrpc":"2.0","id":1,"result":1}` + "\n" + `in {"jsonrpc":"2.0","id":1,"result":2}`,
	`in {"jsonrpc":"2.0","id":0,"result":1}` + "\n" + `in {"jsonrpc":"2.0","id":"","result":1}` + "\n" + `call a`,
	`call a` + "\n" + `call b` + "\n" + `in {"jsonrpc":"2.0","id":0,"result":1}` + "\n" + `in {"jsonrpc":"2.0","id":3,"result":1}`,
	`notify n` + "\n" + `notify n [1,2]`,
	`in {"jsonrpc":"2.0","id":5,"method":"echo","params":{"a":[1,2]}}`,
	`in {"jsonrpc":"2.0","id":"s","method":"echo"}`,
	`in {"jsonrpc":"2.0","id":"","method":"echo","params":null}`,
	`in {"jsonrpc":"2.0","method":"echo","params":1}`,
	`in {"jsonrpc":"2.0","id":1,"method":"fail"}`,
	`in {"jsonrpc":"2.0","id":1,"method":"wire","params":[7]}` + "\n" + `in {"jsonrpc":"2.0","id":2,"method":"wire"}`,
	`in {"jsonrpc":"2.0","id":1,"method":"wrapped"}`,
	`in {"jsonrpc":"2.0","id":1,"method":"quiet"}` + "\n" + `in {"jsonrpc":"2.0","id":2,"method":"twice","params":1}`,
	`in {"jsonrpc":"2.0","id":1,"method":"tell","params":"x"}` + "\n" + `in {"jsonrpc":"2.0","method":"tell"}`,
	`in {"jsonrpc":"2.0","id":1,"method":"other"}` + "\n" + `in {"jsonrpc":"2.0","method":"other"}`,
	`in {"jsonrpc":"2.0","id":1,"method":"n` + bs + `u00e9` + bs + `"` + bs + `u0001"}`,
	`call a` + "\n" + `in {` + "\n" + `call b`,
	`call a` + "\n" + `in {}`,
	`in {"jsonrpc":"1.0","id":1,"method":"echo"}`,
	`in {"jsonrpc":"2.0","id":1,"method":"echo"} `,
	`in [1]` + "\n" + `in {"jsonrpc":"2.0","id":1,"method":"echo"}`,
	`raw "Content-Length: x\r\n\r\n"`,
	`call a` + "\n" + `raw "Content-Length: 9\r\n\r\n{}"`,
	`raw "Content-Length: 40\r\n\r\n{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"echo\"}Content-Length: 2\r\n\r\n{}"`,
	`raw "Content-Type: x\r\n"`,
	``,
}

// script builds a script at random.
func script(rng *rand.Rand) string {
	pick := func(from []string) string { return from[rng.Intn(len(from))] }
	texts := []string{"", "1", `[1,"x"]`, `{"k":null}`, "null", `"s"`}
	ids := []string{"", "1", "2", "3", "4", `"1"`, `"s"`, `""`, "0"}
	var lines []string
	for n := 1 + rng.Intn(9); n > 0; n-- {
		line := ""
		switch k := rng.Intn(20); {
		case k < 6:
			line = pick([]string{"call", "call", "notify"}) + " " + pick([]string{"a", "b"})
			if params := pick(texts[:4]); params != "" {
				line += " " + params
			}
		case k < 12:
			methods := []string{"echo", "fail", "wire", "wrapped", "quiet", "twice", "tell", "other"}
			line = member(`in {"jsonrpc":"2.0"`, "id", pick(ids)) + `,"method":"` + pick(methods) + `"`
			line = member(line, "params", pick(texts)) + "}"
		case k < 19:
			line = member(`in {"jsonrpc":"2.0"`, "id", pick(ids[1:]))
			line = member(line, "result", pick(texts))
			line = member(line, "error", pick([]string{"", "", `{"code":1,"message":"m"}`, `{"code":-2,"message":"","data":[0]}`, "null"})) + "}"
		default:
			line = pick([]string{"in {", "in {}", "in 1", `in {"jsonrpc":"2","id":1}`, `raw "Content-Length: -1\r\n\r\n"`, `raw "\r\n"`})
		}
		if strings.HasPrefix(line, "in ") && rng.Intn(12) == 0 {
			line = "in " + string(mutate(rng, []byte(line[3:]), "{}[]\",: 0123456789-eidmhodrsult"))
		}
		lines = append(lines, line)
	}
	return strings.Join(lines, "\n")
}

// member adds a member to the object that text begins, unless value is
// empty.
func member(text, name, value string) string {
	if value == "" {
		return text
	}
	return text + `,"` + name + `":` + value
}

// link is the connection under one end: what arrives comes from a pipe,
// and what is sent is kept.
type link struct {
	net.Conn
	in *io.PipeReader

	mu     sync.Mutex
	sent   *sync.Cond
	out    bytes.Buffer
	writes int
}

func (l *link) Read(p []byte) (int, error) { return l.in.Read(p) }

func (l *link) Write(p []byte) (int, error) {
	l.mu.Lock()
	defer l.mu.Unlock()
	l.out.Write(p)
	l.writes++
	l.sent.Broadcast()
	return len(p), nil
}

func (l *link) Close() error { return l.in.Close() }

// await returns once there have been writes writes.
func (l *link) await(writes int) {
	l.mu.Lock()
	defer l.mu.Unlock()
	for l.writes < writes {
		l.sent.Wait()
	}
}

// outcome is how one call ended.
type outcome struct {
	done chan struct{}
	text string
}

// answer is the handler of the end under test. It answers by method:
// echo with the parameters, fail with a plain error, wire with a wire
// error that carries the parameters, wrapped with an error that wraps a
// wire error, quiet not at all, twice two times, tell after a
// notification of its own, and anything else as an unknown method.
func answer(c jsonrpc2.Conn, synced chan struct{}) jsonrpc2.Handler {
	return func(ctx context.Context, reply jsonrpc2.Replier, req jsonrpc2.Request) error {
		params := req.Params()
		switch req.Method() {
		case "$sync":
			synced <- struct{}{}
			return nil
		case "echo":
			return reply(ctx, params, nil)
		case "fail":
			return reply(ctx, nil, errors.New("it failed"))
		case "wire":
			wire := &jsonrpc2.WireError{Code: 7, Message: "wire"}
			if len(params) > 0 {
				wire.Data = &params
			}
			return reply(ctx, nil, wire)
		case "wrapped":
			return reply(ctx, nil, fmt.Errorf("%w: detail", jsonrpc2.ErrInvalidParams))
		case "quiet":
			return nil
		case "twice":
			reply(ctx, params, nil)
			return reply(ctx, nil, errors.New("again"))
		case "tell":
			c.Notify(ctx, "told", params)
			return reply(ctx, params, nil)
		}
		return jsonrpc2.MethodNotFound(ctx, reply, req)
	}
}

// frame puts the header in front of body.
func frame(body string) []byte {
	return []byte(fmt.Sprintf("Content-Length: %d\r\n\r\n%s", len(body), body))
}

// raw is the value to pass for parameters written as text.
func raw(text string) any {
	if text == "" {
		return nil
	}
	return json.RawMessage(text)
}

// talk is the answer for a script: the bytes the end sent, how each of
// its calls ended, and the error that ended the connection.
func talk(in []byte) string {
	reader, writer := io.Pipe()
	l := &link{in: reader}
	l.sent = sync.NewCond(&l.mu)
	c := jsonrpc2.NewConn(jsonrpc2.NewHeaderStream(l))
	ctx, cancel := context.WithCancel(context.Background())
	synced := make(chan struct{})
	c.Go(ctx, answer(c, synced))
	feed := func(data []byte) bool {
		_, err := writer.Write(data)
		return err == nil
	}
	// settled reports whether the end has dealt with all that was fed and
	// still reads.
	settled := func() bool {
		if !feed(frame(`{"jsonrpc":"2.0","method":"$sync"}`)) {
			return false
		}
		select {
		case <-synced:
			return true
		case <-c.Done():
			return false
		}
	}
	var calls []*outcome
	answered := map[int]bool{}
	alive := true
	for _, line := range strings.Split(string(in), "\n") {
		if !alive {
			break
		}
		verb, rest, _ := strings.Cut(line, " ")
		method, params, _ := strings.Cut(rest, " ")
		switch verb {
		case "notify":
			c.Notify(ctx, method, raw(params))
		case "call":
			o := &outcome{done: make(chan struct{})}
			calls = append(calls, o)
			l.mu.Lock()
			before := l.writes
			l.mu.Unlock()
			go func() {
				defer close(o.done)
				var result json.RawMessage
				_, err := c.Call(ctx, method, raw(params), &result)
				o.text = ended(result, err)
			}()
			l.await(before + 2)
		case "in":
			alive = feed(frame(rest)) && settled()
			if msg, err := jsonrpc2.DecodeMessage([]byte(rest)); err == nil && alive {
				if response, ok := msg.(*jsonrpc2.Response); ok {
					for n := range calls {
						if response.ID() == jsonrpc2.NewIntID(int64(n+1)) && !answered[n] {
							answered[n] = true
							<-calls[n].done
						}
					}
				}
			}
		case "raw":
			bytes, err := strconv.Unquote(rest)
			if err != nil {
				panic(err)
			}
			feed([]byte(bytes))
			alive = false
		}
	}
	writer.Close()
	<-c.Done()
	cancel()
	var b strings.Builder
	fmt.Fprintf(&b, "out %q\n", l.out.Bytes())
	for _, o := range calls {
		<-o.done
		fmt.Fprintf(&b, "call %s\n", o.text)
	}
	fmt.Fprintf(&b, "end %q", c.Err().Error())
	return b.String()
}

// ended describes how a call ended.
func ended(result json.RawMessage, err error) string {
	var wire *jsonrpc2.WireError
	switch {
	case err == nil:
		return fmt.Sprintf("ok %q", []byte(result))
	case errors.As(err, &wire):
		if wire.Data == nil {
			return fmt.Sprintf("error %d %q nil", wire.Code, wire.Message)
		}
		return fmt.Sprintf("error %d %q %q", wire.Code, wire.Message, []byte(*wire.Data))
	case errors.Is(err, context.Canceled):
		return "pending"
	}
	panic(err)
}
