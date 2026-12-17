// Command gofixtures writes the tables of gopls's parameter types for
// crates/lsptypes and records what Go's encoding/json makes of
// parameters.
//
//	go run . -tables ../../src/table            the types, as Rust
//	go run . -records 600 > /tmp/lsptypes.tsv   inputs made here
//	go run . -answer < inputs > records         inputs given, one a line:
//	                                            a type, a space, the JSON,
//	                                            or a record to answer again
package main

import (
	"bufio"
	"flag"
	"os"
	"sort"
	"strconv"
	"strings"
)

func sortStrings(s []string) { sort.Strings(s) }

func main() {
	count := flag.Int("records", 0, "write this many records for each root")
	seed := flag.Uint64("seed", 1, "the seed of the made inputs")
	answer := flag.Bool("answer", false, "answer the inputs on the standard input")
	tables := flag.String("tables", "", "write the types as Rust into this directory")
	flag.Parse()
	s := newSchema(commandArgRoots(commandRoots(clientRoots(serverRoots()))))
	if *tables != "" {
		s.tables(*tables)
	}
	var out strings.Builder
	if *answer {
		in := bufio.NewScanner(os.Stdin)
		in.Buffer(nil, 1<<24)
		for in.Scan() {
			line := in.Text()
			// A record is taken for its input, so that the seeds
			// can be answered again.
			if quoted, _, isRecord := strings.Cut(line, "\t"); isRecord {
				input, err := strconv.Unquote(quoted)
				if err != nil {
					panic(err)
				}
				line = input
			}
			if line != "" {
				root, params, _ := strings.Cut(line, " ")
				s.record(&out, root, params)
			}
		}
	}
	if *count > 0 {
		s.records(&out, *count, *seed)
	}
	os.Stdout.WriteString(out.String())
}
