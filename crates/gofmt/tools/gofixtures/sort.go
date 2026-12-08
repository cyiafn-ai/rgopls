package main

import (
	"cmp"
	"math/rand"
	"slices"
	"strconv"
	"strings"
)

// sorted is the answer for the header "sort": the numbers of src as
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

// sortList is a random list for the header "sort".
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

// importPieces are the lines of a random import block.
var importPaths = []string{"a", "a", "b", "b", "c", "a/b", "fmt", "os", "C", "unsafe"}
var importNames = []string{"", "", "", "", "x ", "y ", "_ ", ". ", "x /* n */ "}
var importComments = []string{"", "", "", "", " // c", " // d", " /* c */", " /* c */ // d", " /* d */ /* e */", " //c", "\t// c "}

// importBlock is an import declaration in parentheses whose runs have
// duplicates, names, comments before, after and between the specs.
func importBlock(random *rand.Rand) string {
	pick := func(from []string) string { return from[random.Intn(len(from))] }
	var b strings.Builder
	b.WriteString("import (")
	b.WriteString(pick([]string{"\n", "\n", "\n", " // c\n", "\n\n", ""}))
	lines := random.Intn(9)
	if random.Intn(5) == 0 {
		lines = 12 + random.Intn(30)
	}
	for range lines {
		switch random.Intn(16) {
		case 0:
			b.WriteString("\n")
		case 1:
			b.WriteString(pick([]string{"\t// c\n", "\t/* c */\n", "// d\n", "\t/* c\n\td */\n"}))
		case 2:
			b.WriteString("\t/* c */ " + strconv.Quote(pick(importPaths)) + pick(importComments) + "\n")
		case 3:
			b.WriteString("\t" + pick(importNames) + strconv.Quote(pick(importPaths)) + "; " + strconv.Quote(pick(importPaths)) + pick(importComments) + "\n")
		case 4:
			b.WriteString("\t" + pick(importNames) + "`" + pick(importPaths) + "`" + pick(importComments) + "\n")
		default:
			b.WriteString("\t" + pick(importNames) + strconv.Quote(pick(importPaths)) + pick(importComments) + "\n")
		}
	}
	b.WriteString(pick([]string{")\n", ")\n", ")\n", "\n)\n", "\n\n\n)\n", ") // c\n", "\t// c\n)\n"}))
	return b.String()
}

// importFile is a file of a few import blocks and other declarations.
func importFile(random *rand.Rand, pool []string) string {
	var b strings.Builder
	b.WriteString(pool0(random, []string{"package p\n\n", "package p\n", "// Doc.\npackage p\n\n", "package p // c\n"}))
	for range 1 + random.Intn(3) {
		switch random.Intn(8) {
		case 0:
			b.WriteString("import " + pool0(random, importNames) + strconv.Quote(pool0(random, importPaths)) + "\n")
		case 1:
			b.WriteString(pool0(random, pool) + "\n")
		default:
			b.WriteString(importBlock(random))
		}
		b.WriteString(pool0(random, []string{"", "\n", "\n\n", "// c\n"}))
	}
	return b.String()
}

func pool0(random *rand.Rand, from []string) string { return from[random.Intn(len(from))] }
