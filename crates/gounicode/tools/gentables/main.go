// Command gentables writes src/tables.bin, the named character classes that
// a regular expression can ask for with \p{Name}, from the unicode package
// of the Go that runs it.
//
//	GOTOOLCHAIN=go1.27.0 go run crates/gounicode/tools/gentables/main.go > crates/gounicode/src/tables.bin
//
// With -census it prints, for each table, its names, how many characters it
// has and the sum of their code points, for the test in src/table.rs.
//
// The file is a list of entries. An entry is a byte that is 1 if Go's regexp
// adds case variants to the table when a pattern ignores case, a count of
// names in one byte, each name as a length byte and that many bytes, the
// size of the ranges in bytes as a varint, and the ranges. A range is two varints: the gap between
// the end of the range before it and its first character, and its length
// less one. A varint has seven bits to a byte, lowest first, and the high
// bit set on every byte but the last.
package main

import (
	"bufio"
	"encoding/binary"
	"flag"
	"fmt"
	"os"
	"slices"
	"sort"
	"unicode"
)

// A table is a set of characters and the names that find it.
type table struct {
	names []string
	set   *unicode.RangeTable
	// negated says that the table is every character outside set.
	negated bool
	// folds says that regexp/syntax has a table of case variants for it.
	// It has none for LC, although U+0345 folds to a cased letter.
	folds bool
}

// canonical is canonicalName of regexp/syntax without its case rule: a
// lookup ignores the case of ASCII letters, so the file keeps lower case.
func canonical(name string) string {
	var out []byte
	for i := range len(name) {
		c := name[i]
		switch {
		case c == '_' || c == '-' || c == ' ':
			continue
		case 'A' <= c && c <= 'Z':
			c += 'a' - 'A'
		}
		out = append(out, c)
	}
	return string(out)
}

// tables lists every table with its names, in the order in which
// unicodeTable of regexp/syntax looks a name up, so that a name that two
// tables could claim goes to the one Go gives it to.
func tables() []*table {
	var all []*table
	byName := map[string]*table{}
	bySet := map[*unicode.RangeTable]*table{}
	add := func(name string, set *unicode.RangeTable, negated bool) {
		folds := name == "ASCII" || unicode.FoldCategory[name] != nil || unicode.FoldScript[name] != nil
		name = canonical(name)
		if byName[name] != nil {
			return
		}
		t := bySet[set]
		if t == nil || t.negated != negated {
			t = &table{set: set, negated: negated, folds: folds}
			if !negated {
				bySet[set] = t
			}
			all = append(all, t)
		}
		t.names = append(t.names, name)
		byName[name] = t
	}
	sorted := func(m map[string]*unicode.RangeTable) []string {
		keys := make([]string, 0, len(m))
		for key := range m {
			keys = append(keys, key)
		}
		sort.Strings(keys)
		return keys
	}
	add("Any", &unicode.RangeTable{R32: []unicode.Range32{{Lo: 0, Hi: unicode.MaxRune, Stride: 1}}}, false)
	add("Assigned", unicode.Cn, true)
	add("ASCII", &unicode.RangeTable{R16: []unicode.Range16{{Lo: 0, Hi: 0x7F, Stride: 1}}}, false)
	for _, key := range sorted(unicode.Categories) {
		add(key, unicode.Categories[key], false)
	}
	for _, key := range sorted(unicode.Scripts) {
		add(key, unicode.Scripts[key], false)
	}
	aliases := make([]string, 0, len(unicode.CategoryAliases))
	for alias := range unicode.CategoryAliases {
		aliases = append(aliases, alias)
	}
	sort.Strings(aliases)
	for _, alias := range aliases {
		add(alias, unicode.Categories[unicode.CategoryAliases[alias]], false)
	}
	return all
}

// ranges lists the runs of consecutive characters of t, in order.
func ranges(t *table) [][2]rune {
	var out [][2]rune
	start := rune(-1)
	for r := rune(0); r <= unicode.MaxRune+1; r++ {
		in := r <= unicode.MaxRune && unicode.Is(t.set, r) != t.negated
		switch {
		case in && start < 0:
			start = r
		case !in && start >= 0:
			out = append(out, [2]rune{start, r - 1})
			start = -1
		}
	}
	return out
}

func main() {
	census := flag.Bool("census", false, "print the size of each table instead of the file")
	flag.Parse()
	out := bufio.NewWriter(os.Stdout)
	defer out.Flush()
	for _, t := range tables() {
		runs := ranges(t)
		if *census {
			count, sum := 0, 0
			for _, run := range runs {
				for r := run[0]; r <= run[1]; r++ {
					count++
					sum += int(r)
				}
			}
			names := slices.Clone(t.names)
			fmt.Fprintf(out, "%v\t%d\t%d\t%d\t%v\n", names, len(runs), count, sum, t.folds)
			continue
		}
		var packed []byte
		next := rune(0)
		for _, run := range runs {
			packed = binary.AppendUvarint(packed, uint64(run[0]-next))
			packed = binary.AppendUvarint(packed, uint64(run[1]-run[0]))
			next = run[1] + 1
		}
		if t.folds {
			out.WriteByte(1)
		} else {
			out.WriteByte(0)
		}
		out.WriteByte(byte(len(t.names)))
		for _, name := range t.names {
			out.WriteByte(byte(len(name)))
			out.WriteString(name)
		}
		out.Write(binary.AppendUvarint(nil, uint64(len(packed))))
		out.Write(packed)
	}
}
