// Command gofixtures records where slices.SortFunc leaves equal
// elements, one tab-separated record per line, for the tests in src to
// compare with.
//
//	cd crates/gosort/tools/gofixtures
//	GOTOOLCHAIN=go1.27.0 go run . -seeds > ../../src/sorted.tsv
//	GOTOOLCHAIN=go1.27.0 go run . > /tmp/gosort.tsv
//	GOSORT_FIXTURES=/tmp/gosort.tsv cargo test --release -p gosort fixtures
//
// The input of a record is a list of numbers, and the answer is the
// list as slices.SortFunc leaves it when it compares the numbers
// without their last digit. Both are quoted by strconv.Quote.
//
// The seeds are every length up to 13, the shapes of the tests of Go's
// sort package, the adversary's lists, and the lists of found, which
// showed a deliberate mistake in the port. Without -seeds the inputs
// are -n random lists.
package main

import (
	"bufio"
	"cmp"
	"flag"
	"fmt"
	"math/rand"
	"os"
	"slices"
	"strconv"
	"strings"
)

func check(err error) {
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}

// found are the lists that showed a deliberate mistake in the port
// which the other seeds let pass.
var found = []string{
	"60 1 132 33 84 275 226 107 28 209 240 31 122 23 64 65 46 217 218 49 90 31 82",
	"100 201 62 163 24 125 226 87 188 49 140 1 102 203 64 165 26 127 228 89 180 41 142 3",
	"20 31 42 53 64 75 86 97 148 9 100 131 172 333 344 325 356 117 18 319 150 181 202 123 294 165 196 307 218 229 280 271 262 253 244 235",
	"20 31 42 53 64 75 86 97 108 119 300 1 142 123 354 385 136 247 408 439 410 461 12 393 254 455 206 447 228 429 150 161 172 333 294 375 366 197 348 189 320 311 212 233 284 275 266",
	"770 271 42 233 1434 1735 1056 157 418 1319 510 1241 1432 413 1404 475 836 1347 1828 89 10 1741 1892 883 2084 1925 1256 2077 988 1379 1030 1471 622 253 1174 2015 466 907 568 1929 1410 1951 22 213 1634 515 2046 1327 2088 2049 1360 1931 1322 1803 174 1445 316 1867 1258 2039 1290 891 502 343 1804 585 686 847 1778 1659 1640 581 1482 973 1354 855 446 607 2088 499 200 1241 1112 803 1754 165 1626 1027 698 569 420 791 1452 1863 314 945 966 2007 648 299 790 1531 892 213 1834 695 16 1007 1378 159 1210 11 1362 283 354 1815 1466 1067 58 899 2020 1031 1092 1113 1964 1255 976 447 1758 289 980 2051 1302 1543 1674 255 1266 2037 678 1549 1750 1721 1742 803 184 325 276 437 228 429 900 781 552 1513 1934 2055 126 2087 378 1849 1320 1091 802 1383 1684 225 1066 637 738 1289 910 521 1692 53 1064 225 226",
	"930 1861 572 1503 214 1145 2076 787 1718 429 1350 61 992 1923 634 1565 276 1207 2138 849 1770 481 1412 123 1054 1985 696 1627 338 1269 2190 901 1832 543 1474 185 1116 2047 758 1689 390 1321 32 963 1894 605 1536 247 1178 2109 810 1741 452 1383 94 1025 1956 667 1598 309 1230 2161 872 1803 514 1445 156 1087 2018 729 1650 361 1292 3 934 1865 576 1507 218 1149 2070 781 1712 423 1354 65 996 1927 638 1569 270 1201 2132 843 1774 485 1416 127 1058 1989 690 1621 332 1263 2194 905 1836 547 1478 189 1110 2041 752 1683 394 1325 36 967 1898 609 1530 241 1172 2103 814 1745 456 1387 98 1029 1950 661 1592 303 1234 2165 876 1807 518 1449 150 1081 2012 723 1654 365 1296 7 938 1869 570 1501 212 1143 2074 785 1716 427 1358 69 990 1921 632 1563 274 1205 2136 847 1778 489 1410 121 1052 1983 694 1625 336 1267 2198 909 1830 541 1472 183 1114 2045 756 1687 398 1329 30 961 1892 603 1534 245 1176 2107 818 1749 450 1381 92 1023 1954 665 1596 307 1238 2169 870 1801 512 1443 154 1085 2016 727 1658 369 1290 1",
}

func main() {
	onlySeeds := flag.Bool("seeds", false, "record the seeds alone")
	n := flag.Int("n", 200000, "how many random lists to record")
	seed := flag.Int64("seed", 1, "the seed of the random lists")
	flag.Parse()
	out := bufio.NewWriter(os.Stdout)
	defer out.Flush()
	record := func(list string) {
		fmt.Fprintf(out, "%s\t%s\n", strconv.Quote(list), strconv.Quote(string(sorted(list))))
	}
	if *onlySeeds {
		for _, list := range append(sortSeeds(), found...) {
			record(list)
		}
		return
	}
	random := rand.New(rand.NewSource(*seed))
	for range *n {
		record(sortList(random))
	}
}

// sorted is the answer for a list: the numbers of src as
// slices.SortFunc leaves them when it compares them without their last
// digit. The digit shows where equal elements end up, which is what the
// port of the sort has to get right.
func sorted(src string) []byte {
	fields := strings.Fields(src)
	numbers := make([]int, len(fields))
	for i, field := range fields {
		n, err := strconv.Atoi(field)
		check(err)
		numbers[i] = n
	}
	slices.SortFunc(numbers, func(a, b int) int { return cmp.Compare(a/10, b/10) })
	return []byte(join(numbers))
}

func join(numbers []int) string {
	fields := make([]string, len(numbers))
	for i, n := range numbers {
		fields[i] = strconv.Itoa(n)
	}
	return strings.Join(fields, " ")
}

// tagged gives each key a last digit that tells equal keys apart.
func tagged(keys []int) []int {
	out := make([]int, len(keys))
	for i, key := range keys {
		out[i] = key*10 + i%10
	}
	return out
}

// distributions are the inputs of Bentley and McIlroy's sort tests, as
// the tests of Go's sort package have them: n keys of the shape dist
// with the parameter m, changed in the way mode.
func distribution(random *rand.Rand, n, m, dist, mode int) []int {
	keys := make([]int, n)
	j, k := 0, 1
	for i := range keys {
		switch dist {
		case 0: // sawtooth
			keys[i] = i % m
		case 1: // random
			keys[i] = random.Intn(m)
		case 2: // stagger
			keys[i] = (i*m + i) % n
		case 3: // plateau
			keys[i] = min(i, m)
		case 4: // shuffle
			if random.Intn(m) != 0 {
				j += 2
				keys[i] = j
			} else {
				k += 2
				keys[i] = k
			}
		}
	}
	switch mode {
	case 1:
		slices.Reverse(keys)
	case 2:
		slices.Reverse(keys[:n/2])
	case 3:
		slices.Reverse(keys[n/2:])
	case 4:
		slices.Sort(keys)
	case 5:
		for i := range keys {
			keys[i] += i % 5
		}
	}
	return keys
}

// adversary returns n keys on which a quicksort that picks its pivots
// as slices.SortFunc does is slow, after McIlroy's "A Killer Adversary
// for Quicksort": the keys are decided while the sort compares them.
// The sort falls back to its heap sort on them.
func adversary(n int) []int {
	gas := n - 1
	value := make([]int, n)
	for i := range value {
		value[i] = gas
	}
	solid, candidate := 0, 0
	items := make([]int, n)
	for i := range items {
		items[i] = i
	}
	slices.SortFunc(items, func(i, j int) int {
		if value[i] == gas && value[j] == gas {
			if i == candidate {
				value[i] = solid
			} else {
				value[j] = solid
			}
			solid++
		}
		if value[i] == gas {
			candidate = i
		} else if value[j] == gas {
			candidate = j
		}
		return cmp.Compare(value[i], value[j])
	})
	return value
}

// sortSeeds are the lists of the seeds: every length up to 13, where
// the sort changes from insertion sort, the shapes of the sort tests,
// and the adversary's.
func sortSeeds() []string {
	random := rand.New(rand.NewSource(11))
	var lists []string
	for n := range 14 {
		for range 3 {
			lists = append(lists, join(tagged(distribution(random, n, 4, 1, 0))))
		}
	}
	for _, n := range []int{20, 51, 130} {
		for m := 1; m < 2*n; m *= 4 {
			for dist := range 5 {
				for mode := range 6 {
					lists = append(lists, join(tagged(distribution(random, n, m, dist, mode))))
				}
			}
		}
	}
	for _, n := range []int{60, 300} {
		lists = append(lists, join(tagged(adversary(n))))
	}
	return lists
}

// sortList is a random list.
func sortList(random *rand.Rand) string {
	n := random.Intn(40)
	switch random.Intn(8) {
	case 0:
		n = 40 + random.Intn(400)
	case 1:
		return join(tagged(adversary(13 + random.Intn(400))))
	}
	if n == 0 {
		return ""
	}
	m := 1 + random.Intn(2*n)
	return join(tagged(distribution(random, n, m, random.Intn(5), random.Intn(6))))
}
