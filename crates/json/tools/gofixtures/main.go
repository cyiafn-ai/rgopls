// Command gofixtures writes what Go's encoding/json makes of many JSON
// inputs, one line per input, for the test
// parsing_and_writing_agree_with_go_on_fixtures in crates/json.
//
// Run it with the Go version that gopls is built with:
//
//	GOTOOLCHAIN=go1.27.0 go run main.go ../../../../third_party/gopls/marker/testdata > /tmp/json.tsv
//
// The inputs are the JSON files inside the marker test archives, a list of
// edge cases, and 400 random mutations of each. A line holds tab-separated
// fields, with bytes in hexadecimal: the input, the verdict (E for a syntax
// error, O for another error, V for a value), the error offset, and then the
// error text or the compact and indented output.
package main

import (
	"bufio"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"math/rand"
	"os"
	"path/filepath"
	"strings"
)

func main() {
	root := os.Args[1]
	var seeds [][]byte
	filepath.Walk(root, func(p string, info os.FileInfo, err error) error {
		if err != nil || info.IsDir() {
			return nil
		}
		data, _ := os.ReadFile(p)
		parts := strings.Split(string(data), "\n-- ")
		for _, part := range parts {
			nl := strings.IndexByte(part, '\n')
			if nl < 0 {
				continue
			}
			if strings.HasSuffix(strings.TrimSuffix(part[:nl], " --"), ".json") {
				seeds = append(seeds, []byte(part[nl+1:]))
			}
		}
		return nil
	})
	extra := []string{`{"a":1e-7,"b":1e21,"c":-0,"d":123456789012345678901234567890,"e":0.1,"f":1.5e300,"g":[true,false,null]}`,
		`"é😀\ud800x\udc00 <>&     \b\f\n\r\t\/\\\""`, `[1,2.50,-3e+5,4E-2,0.000001,0.0000001,100000000000000000000,1000000000000000000000]`,
		`{"dup":1,"dup":2,"é":"日本語","nested":{"z":1,"a":{"b":[[],{}]}}}`, "\"\x7f\xc3\xa9\xe2\x80\xa8\xff\xe2\x82\"", `-`, `tru`, `nul`, `[`, `{"a"`, `{"a":`, `1e`, `1e+`, `"\u12`, `"\`}
	for _, e := range extra {
		seeds = append(seeds, []byte(e))
	}
	rng := rand.New(rand.NewSource(1))
	out := bufio.NewWriter(os.Stdout)
	defer out.Flush()
	alphabet := []byte("{}[]\",:\\ \n0123456789.-+eEtrufalsn\x00\x01\xff\xc3\xe2\x80u/b")
	emit := func(in []byte) {
		var v any
		err := json.Unmarshal(in, &v)
		if err != nil {
			var se *json.SyntaxError
			if errors.As(err, &se) {
				fmt.Fprintf(out, "%s\tE\t%d\t%s\n", hex.EncodeToString(in), se.Offset, hex.EncodeToString([]byte(se.Error())))
			} else {
				fmt.Fprintf(out, "%s\tO\t0\t%s\n", hex.EncodeToString(in), hex.EncodeToString([]byte(err.Error())))
			}
			return
		}
		b, err := json.Marshal(v)
		if err != nil {
			return
		}
		ind, _ := json.MarshalIndent(v, "", "\t")
		fmt.Fprintf(out, "%s\tV\t0\t%s\t%s\n", hex.EncodeToString(in), hex.EncodeToString(b), hex.EncodeToString(ind))
	}
	for _, s := range seeds {
		emit(s)
		for i := 0; i < 400; i++ {
			m := append([]byte(nil), s...)
			for k := 0; k <= rng.Intn(3); k++ {
				if len(m) == 0 {
					break
				}
				pos := rng.Intn(len(m))
				switch rng.Intn(4) {
				case 0:
					m[pos] = alphabet[rng.Intn(len(alphabet))]
				case 1:
					m = append(m[:pos], m[pos+1:]...)
				case 2:
					m = append(m[:pos], append([]byte{alphabet[rng.Intn(len(alphabet))]}, m[pos:]...)...)
				case 3:
					m = m[:pos]
				}
			}
			emit(m)
		}
	}
}
