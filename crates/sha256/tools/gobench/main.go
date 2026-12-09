// Gobench times Go's crypto/sha256 on the cases of examples/bench.rs and
// prints the same lines, through the Go twin of the stopwatch crate.
//
//	(cd crates/sha256/tools/gobench && GOTOOLCHAIN=go1.27.0 go run .)
package main

import (
	"crypto/sha256"

	"rgopls.local/stopwatch"
)

// input is n bytes that are the same in both programs.
func input(n int) []byte {
	text := make([]byte, n)
	var state uint32 = 1
	for index := range text {
		state = state*1103515245 + 12345
		text[index] = byte(state >> 16)
	}
	return text
}

func main() {
	cases := []struct {
		name string
		size int
	}{{"digest/gomod", 1 << 10}, {"digest/file", 16 << 10}, {"digest/big", 1 << 20}}
	for _, c := range cases {
		data := input(c.size)
		stopwatch.Report(c.name, func() int {
			digest := sha256.Sum256(data)
			return int(digest[0])
		})
	}
}
