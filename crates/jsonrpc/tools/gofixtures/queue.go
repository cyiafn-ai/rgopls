package main

import (
	"context"
	"errors"
	"fmt"
	"io"
	"math/rand"
	"strings"
	"sync"

	"golang.org/x/tools/gopls/internal/protocol"
	"golang.org/x/tools/internal/jsonrpc2"
)

// queueSeeds are scripts for a server end that runs requests the way
// gopls does, behind protocol.Handlers and protocol.ServerHandler. A
// script has one step a line:
//
//	in BODY  a framed message with this body arrives
//	open     the handler that has waited longest at the gate goes on
//
// A request is handled by its method: see floor.work.
var queueSeeds = []string{
	``,
	req("1", "echo", `{"a":[1,2]}`),
	req("", "echo", "1"),
	req("1", "fail", "") + "\n" + req("2", "other", "") + "\n" + req("", "other", ""),
	// Requests run one at a time, in the order they arrived.
	req("1", "gate", `"first"`) + "\n" + req("2", "echo", `"second"`) + "\n" + req("", "gate", "") + "\n" + req("3", "echo", "") + "\nopen\nopen",
	req("1", "gate", "") + "\n" + req("2", "gate", "") + "\n" + req("3", "gate", "") + "\nopen\nopen",
	"open\n" + req("1", "gate", "1") + "\nopen\nopen\n" + req("2", "gate", "2"),
	// A request that calls Async lets the next one start.
	req("1", "async", `"slow"`) + "\n" + req("2", "echo", `"quick"`) + "\nopen",
	req("1", "async", "") + "\n" + req("2", "async", "") + "\n" + req("3", "gate", "") + "\n" + req("4", "echo", "") + "\nopen\nopen\nopen",
	req("1", "gate", "") + "\n" + req("2", "async", "") + "\n" + req("3", "echo", "") + "\nopen\nopen",
	req("", "async", "") + "\n" + req("1", "echo", "") + "\nopen",
	// Cancelling: before the turn, during it, after it, and of nothing.
	req("1", "gate", "") + "\n" + req("2", "echo", `"never"`) + "\n" + cancel("", `{"id":2}`) + "\nopen",
	req("1", "gate", `"done"`) + "\n" + cancel("", `{"id":1}`) + "\nopen",
	req("1", "wait", "") + "\n" + req("2", "echo", "") + "\n" + cancel("", `{"id":1}`),
	req("1", "late", `"result"`) + "\n" + cancel("", `{"id":1}`) + "\n" + cancel("", `{"id":1}`),
	req("1", "echo", "") + "\n" + cancel("", `{"id":1}`) + "\n" + req("1", "late", ""),
	cancel("", `{"id":1}`) + "\n" + req("1", "echo", ""),
	req("1", "gate", "") + "\n" + req("2", "fail", "") + "\n" + req("3", "other", "") + "\n" + cancel("", `{"id":2}`) + "\n" + cancel("", `{"id":3}`) + "\nopen",
	req("1", "async", "") + "\n" + req("2", "wait", "") + "\n" + cancel("", `{"id":1}`) + "\n" + cancel("", `{"id":2}`) + "\nopen",
	req(`"a"`, "wait", "") + "\n" + cancel("", `{"id":"a"}`),
	req(`"1"`, "wait", "") + "\n" + req("1", "echo", "") + "\n" + cancel("", `{"id":1}`) + "\n" + cancel("", `{"id":"1"}`),
	req(`""`, "late", "") + "\n" + cancel("", `{"id":0}`),
	req("0", "late", "") + "\n" + cancel("", `{"id":""}`),
	// A notification cannot be cancelled, and holds the queue.
	req("", "wait", "") + "\n" + req("1", "echo", "") + "\n" + cancel("", `{"id":1}`),
	// Two calls with one id: the entry of the second replaces the first,
	// and the answer to either removes it.
	req("1", "gate", `"a"`) + "\n" + req("1", "gate", `"b"`) + "\n" + cancel("", `{"id":1}`) + "\nopen\nopen",
	req("1", "async", `"a"`) + "\n" + req("1", "late", `"b"`) + "\nopen\n" + cancel("", `{"id":1}`),
	req("1", "async", `"a"`) + "\n" + req("1", "async", `"b"`) + "\n" + cancel("", `{"id":1}`) + "\nopen\nopen",
	// The cancel message itself.
	cancel("7", `{"id":1}`) + "\n" + cancel(`"c"`, ""),
	req("1", "late", "") + "\n" + cancel("7", `{"id":1}`),
	cancel("1", "null") + "\n" + cancel("2", "{}") + "\n" + cancel("3", `{"id":null}`) + "\n" + cancel("", "{}"),
	cancel("1", "[1]") + "\n" + cancel("2", `"x"`) + "\n" + cancel("3", "7") + "\n" + cancel("4", "true") + "\n" + cancel("", "[]"),
	cancel("1", `{"id":true}`) + "\n" + cancel("2", `{"id":false}`) + "\n" + cancel("3", `{"id":[]}`) + "\n" + cancel("4", `{"id":{}}`),
	cancel("1", `{"id":[1,"a",null,true,{"b":1.5,"a":[]}]}`),
	cancel("1", `{"id":{"z":1e21,"y":1e20,"x":0.000001,"w":1e-7,"v":100000,"u":1000000,"t":-0,"s":0.0001,"r":0.00001}}`),
	cancel("1", `{"id":{"b":1,"a":2,"b":[3],"":null,"B":"x y"}}`),
	cancel("1", `{"id":[123456789,1.2345678901234567e+30,5e-324,1.7976931348623157e308,-2.5e-7,123456.7,1234567.8]}`),
	cancel("1", `{"id":[1e999]}`) + "\n" + cancel("2", `{"id":1e999}`) + "\n" + cancel("3", `{"id":-1e999}`),
	cancel("1", `{"id":["a`+bs+`u00e9`+bs+`n"]}`) + "\n" + cancel("2", "{\"id\":[\"\xff\"]}"),
	cancel("1", `{"ID":1e999}`) + "\n" + cancel("2", `{"id":1e999,"id":1}`) + "\n" + cancel("3", `{"id":1,"Id":[0,1E999,-1e999]}`),
	cancel("1", `{"id":{"a":{"b c":[1e999]}}}`) + "\n" + cancel("2", `{"id":[{"k":1e+999}]}`) + "\n" + cancel("3", `{"id":[[2,[1e999]]]}`),
	cancel("1", `{"x":1e999,"id":[1e-999]}`) + "\n" + cancel("2", `{"id":{"a":1e999,"a":2}}`) + "\n" + cancel("3", `{"id":{"":1e999}}`),
	cancel("1", `{"id":["`+bs+`"1e888,",1e999]}`) + "\n" + cancel("2", `{"id":1.5e999}`) + "\n" + cancel("3", `{"id":[-0.1E+999]}`),
	cancel("1", `{"id":{"a":1},"id":{"b":2}}`) + "\n" + cancel("2", `{"id":1,"id":null}`) + "\n" + cancel("3", `{"id":[1],"id":"s"}`),
	req("1", "late", "") + "\n" + cancel("", `{"ID":1}`),
	req("1", "late", "") + "\n" + req("2", "late", "") + "\n" + cancel("", `{"id":1,"Id":2}`) + "\n" + cancel("", `{"id":1}`),
	req("1", "late", "") + "\n" + cancel("", `{"id":1.9}`),
	req("0", "late", "") + "\n" + cancel("", `{"id":-0.9}`),
	req("-1", "late", "") + "\n" + cancel("", `{"id":-1.5}`),
	req("200", "late", "") + "\n" + cancel("", `{"id":2e2}`),
	req("9007199254740992", "late", "") + "\n" + cancel("", `{"id":9007199254740993}`),
	req("9223372036854775807", "late", "") + "\n" + cancel("", `{"id":9223372036854775807}`),
	req("-9223372036854775808", "late", "") + "\n" + cancel("", `{"id":1e30}`),
	req("-9223372036854775808", "wait", "") + "\n" + cancel("", `{"id":-1e30}`),
	req("-9223372036854775808", "wait", "") + "\n" + cancel("", `{"id":-9223372036854775808}`),
	req(`"a b"`, "late", "") + "\n" + cancel("", `{"id":"a`+bs+`u0020b","x":{}}`),
	req("1", "late", "") + "\n" + cancel("", `{"id":"1"}`) + "\n" + cancel("", `{"id":[1]}`) + "\n" + cancel("", `{"id":1}`),
	// What ends the connection, and what goes on after it.
	req("1", "gate", `"held"`) + "\n" + req("2", "echo", "") + "\nin {\nopen\n" + req("3", "echo", ""),
	req("1", "echo", "") + "\n" + `in {"jsonrpc":"2.0","id":1,"result":1}` + "\n" + req("2", "echo", ""),
	`in {"jsonrpc":"2.0","id":1,"method":"$/cancelRequest","params":{"id":1}}`,
}

// req is the step in which a request arrives. Without an id it is a
// notification, and without params it has none.
func req(id, method, params string) string {
	line := member(`in {"jsonrpc":"2.0"`, "id", id) + `,"method":"` + method + `"`
	return member(line, "params", params) + "}"
}

// cancel is the step in which a $/cancelRequest arrives.
func cancel(id, params string) string { return req(id, "$/cancelRequest", params) }

// cancelled are the parameters a $/cancelRequest of a random script has,
// when they do not name one of its requests.
var cancelled = []string{
	"", "null", "{}", "[1]", `"x"`, "7", "true", `{"id":null}`, `{"id":true}`, `{"id":1.9}`, `{"id":-0.9}`,
	`{"id":2e0}`, `{"id":"1"}`, `{"id":""}`, `{"ID":2}`, `{"id":1,"id":2}`, `{"id":2,"Id":1}`, `{"id":1e30}`,
	`{"id":1e999}`, `{"id":"a","x":{}}`, `{"id":"` + bs + `u0061"}`, `{"id":0}`,
}

// numbers are the numbers of a random value.
var numbers = []string{
	"0", "-0", "1", "-7", "1.5", "100000", "999999", "1000000", "1e6", "123456789", "1e20", "1e21", "1e-4",
	"0.0001", "0.00001", "1e-5", "1.2345678901234567e+30", "5e-324", "1.7976931348623157e308", "0.1",
	"-2.5e-7", "123456.7", "1234567.8", "-0.0", "1e999", "12345678901234567890", "0.30000000000000004",
	"1E2", "4.0", "1e+300", "99999.5", "999999.5", "1e-999", "-1E+999",
}

// value builds a JSON value at random.
func value(rng *rand.Rand, depth int) string {
	texts := []string{`""`, `"a"`, `"b c"`, `"<nil>"`, `"` + bs + `u00e9"`, `"` + bs + `n"`, `"z:1"`, `"B"`, `"[]"`}
	switch k := rng.Intn(12); {
	case k < 4:
		return numbers[rng.Intn(len(numbers))]
	case k < 6:
		return texts[rng.Intn(len(texts))]
	case k < 8:
		return []string{"null", "true", "false"}[rng.Intn(3)]
	case depth == 0:
		return []string{"[]", "{}"}[rng.Intn(2)]
	}
	var parts []string
	object := rng.Intn(2) == 0
	for n := rng.Intn(4); n > 0; n-- {
		part := value(rng, depth-1)
		if object {
			part = texts[rng.Intn(len(texts))] + ":" + part
		}
		parts = append(parts, part)
	}
	if object {
		return "{" + strings.Join(parts, ",") + "}"
	}
	return "[" + strings.Join(parts, ",") + "]"
}

// queueScript builds a script at random.
func queueScript(rng *rand.Rand) string {
	pick := func(from []string) string { return from[rng.Intn(len(from))] }
	ids := []string{"1", "2", "3", `"a"`, "1"}
	methods := []string{"echo", "echo", "fail", "gate", "gate", "wait", "late", "late", "async", "async", "other"}
	var lines []string
	for n := 2 + rng.Intn(14); n > 0; n-- {
		line := "open"
		switch k := rng.Intn(80); {
		case k < 32:
			id, method := pick(ids), pick(methods)
			if rng.Intn(8) == 0 {
				// Most notifications are of a kind that ends.
				id, method = "", pick(append(methods[:5:5], methods[rng.Intn(len(methods))]))
			}
			line = req(id, method, pick([]string{"", "1", `"p"`, `{"k":null}`, "null"}))
		case k < 57:
			params := `{"id":` + pick(ids) + `}`
			switch rng.Intn(8) {
			case 0:
				params = pick(cancelled)
			case 1:
				params = `{"id":` + value(rng, 3) + `}`
			}
			line = cancel(pick([]string{"", "", "", "", "9", `"c"`}), params)
		case k < 58:
			line = pick([]string{"in {", "in {}", `in {"jsonrpc":"2.0","id":1,"result":1}`})
		}
		if strings.HasPrefix(line, "in ") && rng.Intn(60) == 0 {
			line = "in " + string(mutate(rng, []byte(line[3:]), "{}[]\",: 0123456789-eidmhodrsulanc$/RqgEyw"))
		}
		lines = append(lines, line)
	}
	return strings.Join(lines, "\n")
}

// Where a request is.
const (
	queued  = iota // it has arrived and has not started
	running        // its handler runs
	gated          // its handler waits at the gate
	waiting        // its handler waits to be cancelled
	done           // its answer is sent, or it needed none
)

// slot is one request that arrived.
type slot struct {
	state int
	// released says that the next request may start.
	released bool
	// ctx is what a waiting handler waits on.
	ctx context.Context
}

type slotKey struct{}

// floor keeps track of the requests of one script. Go makes no promise
// about the order of two answers when one handler ends and the next
// starts, and this fixes one: a handler starts when no earlier one runs,
// so the earlier answer is sent first. It also tells the script when
// nothing more will happen without a further step.
type floor struct {
	mu    sync.Mutex
	moved *sync.Cond
	slots []*slot
	// reading says that the reader may not have seen all of a step yet.
	reading bool
	// shut says that the script is over and nothing waits any more.
	shut bool
}

// set changes what a slot holds and tells whoever waits.
func (f *floor) set(change func()) {
	f.mu.Lock()
	defer f.mu.Unlock()
	change()
	f.moved.Broadcast()
}

// until waits for a condition on the slots.
func (f *floor) until(met func() bool) {
	f.mu.Lock()
	defer f.mu.Unlock()
	for !met() {
		f.moved.Wait()
	}
}

// front is the handler the connection calls, on the goroutine that
// reads. It gives each request its slot before gopls's handlers see it.
func (f *floor) front(synced chan struct{}, inner jsonrpc2.Handler) jsonrpc2.Handler {
	return func(ctx context.Context, reply jsonrpc2.Replier, req jsonrpc2.Request) error {
		switch req.Method() {
		case "$sync":
			synced <- struct{}{}
			return nil
		case "$/cancelRequest":
			return inner(ctx, reply, req)
		}
		s := &slot{}
		f.set(func() { f.slots = append(f.slots, s) })
		return inner(context.WithValue(ctx, slotKey{}, s), reply, req)
	}
}

// enter is the handler behind protocol.Handlers. It waits until no
// earlier request runs, and then goes on as gopls does.
func (f *floor) enter(ctx context.Context, reply jsonrpc2.Replier, req jsonrpc2.Request) error {
	s := ctx.Value(slotKey{}).(*slot)
	f.until(func() bool {
		for _, earlier := range f.slots {
			if earlier == s {
				break
			}
			if earlier.state == running {
				return false
			}
		}
		s.state = running
		return true
	})
	answer := func(ctx context.Context, result any, err error) error {
		f.set(func() { s.released = true })
		sent := reply(ctx, result, err)
		f.set(func() { s.state = done })
		return sent
	}
	return protocol.ServerHandler(nil, f.work)(ctx, answer, req)
}

// work answers a request by its method: echo with the parameters, fail
// with a plain error, gate with the parameters once the gate opens for
// it, async the same after letting the next request start, wait with
// the error of its context once it is cancelled, late with the
// parameters once it is cancelled, and anything else as an unknown
// method.
func (f *floor) work(ctx context.Context, reply jsonrpc2.Replier, req jsonrpc2.Request) error {
	s := ctx.Value(slotKey{}).(*slot)
	params := req.Params()
	park := func() {
		f.set(func() { s.state = gated })
		f.until(func() bool { return s.state == running || f.shut })
	}
	sleep := func() {
		f.set(func() { s.state, s.ctx = waiting, ctx })
		<-ctx.Done()
		f.until(func() bool { return !f.reading || f.shut })
		f.set(func() { s.state = running })
	}
	switch req.Method() {
	case "echo":
		return reply(ctx, params, nil)
	case "fail":
		return reply(ctx, nil, errors.New("it failed"))
	case "gate":
		park()
		return reply(ctx, params, nil)
	case "async":
		f.set(func() { s.released = true })
		jsonrpc2.Async(ctx)
		park()
		return reply(ctx, params, nil)
	case "wait":
		sleep()
		return reply(ctx, nil, ctx.Err())
	case "late":
		sleep()
		return reply(ctx, params, nil)
	}
	return jsonrpc2.MethodNotFound(ctx, reply, req)
}

// open lets the handler that has waited longest at the gate go on.
func (f *floor) open() {
	f.set(func() {
		for _, s := range f.slots {
			if s.state == gated {
				s.state = running
				return
			}
		}
	})
}

// quiet waits until nothing more will happen without a further step: no
// handler runs, none is about to wake, and none is about to start.
func (f *floor) quiet() {
	f.until(func() bool {
		for n, s := range f.slots {
			switch {
			case s.state == running,
				s.state == waiting && s.ctx.Err() != nil,
				s.state == queued && (n == 0 || f.slots[n-1].released):
				return false
			}
		}
		return true
	})
}

// states names where each request is.
func (f *floor) states() string {
	f.mu.Lock()
	defer f.mu.Unlock()
	names := []string{"queued", "running", "gated", "waiting", "done"}
	var b strings.Builder
	for _, s := range f.slots {
		b.WriteString(" " + names[s.state])
	}
	return b.String()
}

// queue is the answer for a script: the bytes the end sent, where each
// of its requests is when the script is over, and the error that ended
// the connection, or - if it still reads.
func queue(in []byte) string {
	reader, writer := io.Pipe()
	l := &link{in: reader}
	l.sent = sync.NewCond(&l.mu)
	c := jsonrpc2.NewConn(jsonrpc2.NewHeaderStream(l))
	ctx, stop := context.WithCancel(context.Background())
	f := &floor{}
	f.moved = sync.NewCond(&f.mu)
	synced := make(chan struct{})
	c.Go(ctx, f.front(synced, protocol.Handlers(f.enter)))
	// arrived feeds one message and reports whether the end has dealt
	// with it and still reads.
	arrived := func(body string) bool {
		f.set(func() { f.reading = true })
		defer f.set(func() { f.reading = false })
		for _, data := range [][]byte{frame(body), frame(`{"jsonrpc":"2.0","method":"$sync"}`)} {
			if _, err := writer.Write(data); err != nil {
				return false
			}
		}
		select {
		case <-synced:
			return true
		case <-c.Done():
			return false
		}
	}
	alive := true
	for _, line := range strings.Split(string(in), "\n") {
		verb, rest, _ := strings.Cut(line, " ")
		switch {
		case verb == "open":
			f.open()
		case verb == "in" && alive:
			alive = arrived(rest)
		}
		f.quiet()
	}
	l.mu.Lock()
	out := l.out.String()
	l.mu.Unlock()
	answer := fmt.Sprintf("out %q\nslots%s\nend ", out, f.states())
	f.set(func() { f.shut = true })
	stop()
	writer.Close()
	<-c.Done()
	f.until(func() bool {
		for _, s := range f.slots {
			if s.state != done {
				return false
			}
		}
		return true
	})
	if alive {
		return answer + "-"
	}
	return answer + fmt.Sprintf("%q", c.Err().Error())
}
