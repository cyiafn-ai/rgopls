package main

import (
	"bufio"
	"bytes"
	"os"
	"os/exec"
	"strconv"
)

// survive records the packages of next in other processes of this
// program, one after the other, because Go's checker can overflow its
// stack, and that ends a process whatever it defers. Such a package
// gets the answer "overflow", and a new process goes on behind it.
//
// A process is asked for the packages from one on (-from). It writes
// each record when it has it, so the package after the last record is
// the one it died on.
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
		records := bufio.NewReader(pipe)
		for {
			record, err := records.ReadString('\n')
			if err != nil {
				break
			}
			out.WriteString(record)
			done++
			next()
		}
		if child.Wait() == nil {
			return
		}
		version, sources, ok := next()
		if !ok || !bytes.Contains(said.Bytes(), []byte("fatal error: stack overflow")) {
			out.Flush()
			os.Stderr.Write(said.Bytes())
			os.Exit(1)
		}
		write(out, program(version, sources), "overflow")
		done++
	}
}
