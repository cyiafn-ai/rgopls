package main

import (
	"bufio"
	"bytes"
	"os"
	"os/exec"
	"strconv"
	"time"
)

// patience is how long survive waits for a process to say that it
// has come to the package it starts from, which takes five seconds for
// 300,000 packages, and then for each record. Go answers a package in
// a millisecond.
var patience = map[bool]time.Duration{false: time.Minute, true: 5 * time.Second}

// silent is the answer for a package that Go did not answer within
// patience: a lookup of go/types that goes down through structs
// without end, until the memory is used up. Nobody waits for how that
// ends, and the Rust checker says of such a package what it says of
// one that Go panics on, so the record allows that answer.
const silent = "silent\nor\n" + panicked

// deadlock is what the Go runtime says when the checker waits for a
// lock that it holds itself, as it does when it unpacks an instance
// inside the unpacking of that instance: the process ends, where a
// program with more goroutines would wait without end. The package
// gets the answer silent.
const deadlock = "fatal error: all goroutines are asleep - deadlock!"

// survive records the packages of next in other processes of this
// program, one after the other, because Go's checker can overflow its
// stack, and that ends a process whatever it defers, and because it
// can go on without end. A package that overflows the stack gets the
// answer "overflow" and one that a process is silent on is killed and
// gets the answer silent, as does one on which the checker waits for
// itself (deadlock), and a new process goes on behind it.
//
// A process is asked for the packages from one on (-from). It writes
// an empty line when it has come to that package and each record when
// it has it, so the package after the last record is the one it died
// on.
func survive(next func() (string, []string, bool), args []string) {
	out := bufio.NewWriter(os.Stdout)
	defer out.Flush()
	done := 0
	for {
		child := exec.Command(os.Args[0], append([]string{"-from", strconv.Itoa(done)}, args...)...)
		var said bytes.Buffer
		child.Stderr = &said
		pipe, err := child.StdoutPipe()
		if err != nil {
			panic(err)
		}
		if err := child.Start(); err != nil {
			panic(err)
		}
		records := make(chan string)
		go func() {
			defer close(records)
			lines := bufio.NewReader(pipe)
			for {
				record, err := lines.ReadString('\n')
				if err != nil {
					return
				}
				records <- record
			}
		}()
		killed, ready := false, false
		for reading := true; reading; {
			select {
			case record, ok := <-records:
				if !ok {
					reading = false
					break
				}
				if record == "\n" {
					ready = true
					break
				}
				out.WriteString(record)
				done++
				next()
			case <-time.After(patience[ready]):
				killed = true
				child.Process.Kill()
			}
		}
		if child.Wait() == nil {
			return
		}
		version, sources, ok := next()
		answer := "overflow"
		if killed || bytes.Contains(said.Bytes(), []byte(deadlock)) {
			answer = silent
		} else if !bytes.Contains(said.Bytes(), []byte("fatal error: stack overflow")) {
			ok = false
		}
		if !ok {
			out.Flush()
			os.Stderr.Write(said.Bytes())
			os.Exit(1)
		}
		if _, files := parse(groups(sources)); mayDecline(flat(files)) {
			answer += "\nor\n" + unbuilt
		}
		write(out, program(version, sources), answer)
		done++
	}
}
