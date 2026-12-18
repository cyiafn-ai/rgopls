// Command genlower prints src/lower.rs, the table behind to_lower, from the
// unicode package of the Go that runs it.
//
//	GOTOOLCHAIN=go1.27.0 go run crates/gounicode/tools/genlower/main.go > crates/gounicode/src/lower.rs
//	cargo fmt --all
package main

import (
	"fmt"
	"runtime"
	"unicode"
)

// A run is the code points low, low+step, ... up to high, each of which
// unicode.ToLower moves by delta.
type run struct{ low, high, step, delta rune }

func main() {
	var runs []run
	for r := rune(0); r <= unicode.MaxRune; r++ {
		delta := unicode.ToLower(r) - r
		if delta == 0 {
			continue
		}
		if n := len(runs); n > 0 && extend(&runs[n-1], r, delta) {
			continue
		}
		runs = append(runs, run{r, r, 1, delta})
	}
	fmt.Printf("//! How the characters of Unicode %s go to lower case, as Go's `unicode.ToLower` reports it.\n", unicode.Version)
	fmt.Printf("//!\n//! Generated from Go %s by `tools/genlower`. Do not edit.\n\n", runtime.Version()[2:])
	fmt.Printf("/// Sorted runs flattened to `low, high, step, delta`: the characters\n")
	fmt.Printf("/// `low`, `low + step` and so on up to `high` go to themselves plus\n")
	fmt.Printf("/// `delta`. Every other character is its own lower case.\n")
	fmt.Printf("pub static RUNS: [i32; %d] = [", 4*len(runs))
	for _, r := range runs {
		fmt.Printf("0x%04X, 0x%04X, %d, %d, ", r.low, r.high, r.step, r.delta)
	}
	fmt.Printf("];\n")
}

// extend adds r, which moves by delta, to the run if it continues it.
func extend(last *run, r, delta rune) bool {
	if last.delta != delta {
		return false
	}
	if last.low == last.high && (r-last.low == 1 || r-last.low == 2) {
		last.step = r - last.low
		last.high = r
		return true
	}
	if r-last.high == last.step {
		last.high = r
		return true
	}
	return false
}
