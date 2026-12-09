package main

import (
	"math/rand"
	"strconv"
	"strings"
)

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
