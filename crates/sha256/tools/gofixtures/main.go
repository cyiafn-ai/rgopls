// Command gofixtures records what Go's crypto/sha256 answers.
//
//	go run . > ../../src/testdata/digests.tsv
//
// A line is an input and its digest, both in hexadecimal. The inputs
// are every length from nothing to a few blocks, because the padding
// of the last block is where an implementation goes wrong, and a few
// long ones.
package main

import (
	"bufio"
	"crypto/sha256"
	"encoding/hex"
	"fmt"
	"math/rand"
	"os"
)

func main() {
	out := bufio.NewWriter(os.Stdout)
	defer out.Flush()
	random := rand.New(rand.NewSource(1))
	lengths := []int{}
	for length := 0; length <= 260; length++ {
		lengths = append(lengths, length)
	}
	lengths = append(lengths, 511, 512, 513, 1000, 4096, 4097)
	for _, length := range lengths {
		input := make([]byte, length)
		random.Read(input)
		digest := sha256.Sum256(input)
		fmt.Fprintf(out, "%s\t%s\n", hex.EncodeToString(input), hex.EncodeToString(digest[:]))
	}
}
