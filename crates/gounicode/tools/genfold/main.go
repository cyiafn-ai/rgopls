// Command genfold prints src/fold.rs, the table behind simple_fold, from the
// unicode package of the Go that runs it.
//
//	GOTOOLCHAIN=go1.27.0 go run crates/gounicode/tools/genfold/main.go > crates/gounicode/src/fold.rs
//	cargo fmt --all
package main

import (
	"fmt"
	"runtime"
	"unicode"
)

// A run is a range of consecutive code points that fold the same way: each
// moves by delta, or, when delta is zero, the run is pairs that fold to each
// other, so that an even offset moves up one and an odd offset down one.
type run struct{ low, high, delta rune }

func main() {
	var runs []run
	for r := rune(0); r <= unicode.MaxRune; r++ {
		delta := unicode.SimpleFold(r) - r
		if delta == 0 {
			continue
		}
		if n := len(runs); n > 0 && runs[n-1].high == r-1 && extend(&runs[n-1], r, delta) {
			continue
		}
		runs = append(runs, run{r, r, delta})
	}
	fmt.Printf("//! How the characters of Unicode %s fold, as Go's `unicode.SimpleFold` reports it.\n", unicode.Version)
	fmt.Printf("//!\n//! Generated from Go %s by `tools/genfold`. Do not edit.\n\n", runtime.Version()[2:])
	fmt.Printf("/// The first character that folds to another one.\n")
	fmt.Printf("pub const MIN: char = '\\u{%X}';\n", runs[0].low)
	fmt.Printf("/// The last character that folds to another one.\n")
	fmt.Printf("pub const MAX: char = '\\u{%X}';\n\n", runs[len(runs)-1].high)
	fmt.Printf("/// Sorted runs of consecutive characters, flattened to `low, high, delta`\n")
	fmt.Printf("/// triples. A character in a run folds to itself plus `delta`. A `delta` of\n")
	fmt.Printf("/// zero marks a run of pairs: an even offset from `low` folds one up, an odd\n")
	fmt.Printf("/// offset one down.\n")
	fmt.Printf("pub static RUNS: [i32; %d] = [", 3*len(runs))
	for _, r := range runs {
		fmt.Printf("0x%04X, 0x%04X, %d, ", r.low, r.high, r.delta)
	}
	fmt.Printf("];\n")
}

// extend adds r, which folds by delta and follows the run directly, to the
// run if it continues the run's pattern.
func extend(last *run, r, delta rune) bool {
	if last.delta == delta && last.delta != 0 {
		last.high = r
		return true
	}
	paired := last.delta == 0 || (last.low == last.high && last.delta == 1)
	want := rune(1)
	if (r-last.low)%2 == 1 {
		want = -1
	}
	if paired && delta == want {
		last.delta = 0
		last.high = r
		return true
	}
	return false
}
