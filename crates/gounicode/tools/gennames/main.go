// Command gennames writes src/names.bin, the names of characters that
// golang.org/x/text/unicode/runenames gives, at the version gopls v0.24.0
// requires, as a Go 1.27 build of it reads them (Unicode 17.0.0).
//
//	cd crates/gounicode/tools/gennames
//	GOTOOLCHAIN=go1.27.0 go run . > ../../src/names.bin
//
// Surrogates are left out: no Go text holds one.
//
// With -census it prints how many characters have a name and the FNV-1a
// hash, 64 bits, of the lines "XXXX;NAME\n" of them all, with the
// character in upper-case hexadecimal, for the test in src/names.rs.
//
// The file has two parts. The first is the names that many characters
// share, such as "<CJK Ideograph>": a count as a varint, then for each
// range of characters with one such name its first character and its
// length less one as varints and the name as a length byte and that many
// bytes. The second is every other name, in the order of the characters,
// each as the gap after the character before it as a varint, how many
// bytes it shares with the name before it as a byte, and the rest as a
// length byte and that many bytes. A varint has seven bits to a byte,
// lowest first, and the high bit set on every byte but the last.
package main

import (
	"bufio"
	"encoding/binary"
	"flag"
	"fmt"
	"hash/fnv"
	"os"
	"unicode/utf8"

	"golang.org/x/text/unicode/runenames"
)

// named is a character and its name.
type named struct {
	r    rune
	name string
}

// span is a range of characters that share a name.
type span struct {
	first, last rune
	name        string
}

func main() {
	census := flag.Bool("census", false, "print the count and hash of the names")
	flag.Parse()
	var all []named
	counts := map[string]int{}
	for r := rune(0); r <= utf8.MaxRune; r++ {
		if name := runenames.Name(r); name != "" && utf8.ValidRune(r) {
			all = append(all, named{r, name})
			counts[name]++
		}
	}
	if *census {
		h := fnv.New64a()
		for _, n := range all {
			fmt.Fprintf(h, "%X;%s\n", n.r, n.name)
		}
		fmt.Printf("%d %d\n", len(all), h.Sum64())
		return
	}
	var spans []span
	var singles []named
	for _, n := range all {
		if counts[n.name] == 1 {
			singles = append(singles, n)
			continue
		}
		if k := len(spans) - 1; k >= 0 && spans[k].name == n.name && spans[k].last+1 == n.r {
			spans[k].last = n.r
			continue
		}
		spans = append(spans, span{n.r, n.r, n.name})
	}
	w := bufio.NewWriter(os.Stdout)
	defer w.Flush()
	varint := func(v uint64) { w.Write(binary.AppendUvarint(nil, v)) }
	text := func(s string) {
		if len(s) > 255 {
			panic("long name " + s)
		}
		w.WriteByte(byte(len(s)))
		w.WriteString(s)
	}
	varint(uint64(len(spans)))
	for _, s := range spans {
		varint(uint64(s.first))
		varint(uint64(s.last - s.first))
		text(s.name)
	}
	prev, before := rune(-1), ""
	for _, n := range singles {
		shared := 0
		for shared < len(n.name) && shared < len(before) && shared < 255 && n.name[shared] == before[shared] {
			shared++
		}
		varint(uint64(n.r - prev - 1))
		w.WriteByte(byte(shared))
		text(n.name[shared:])
		prev, before = n.r, n.name
	}
}
