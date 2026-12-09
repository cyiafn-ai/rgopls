package main

import (
	"math/rand"
	"strings"
)

// foldingEdited is text after a few edits that leave most Go files Go
// files and move what folds: lines joined and split at brackets, line
// ends with a carriage return, comments of every kind put in, line
// comments, raw strings in the place of other strings, characters of
// more than one byte. One text in ten gets an edit that may break it.
func foldingEdited(rng *rand.Rand, text string) string {
	for range rng.Intn(7) {
		text = foldingEdit(rng, text)
	}
	if rng.Intn(10) == 0 {
		text = foldingBreak(rng, text)
	}
	return text
}

// at is a random place of text where one of the bytes of set stands,
// or -1.
func at(rng *rand.Rand, text, set string) int {
	if text == "" {
		return -1
	}
	start := rng.Intn(len(text))
	if i := strings.IndexAny(text[start:], set); i >= 0 {
		return start + i
	}
	return strings.IndexAny(text, set)
}

var foldingComments = []string{
	"/* c */", "/* a\n b */", "/*\n*/", "// c\n", "// a\n// b\n", "/* a */ // b\n", "/* \u00e9\n\U0001F600 */",
	"//line x.go:1\n", "//line x.go:7\n", "//line :3\n", "//line x.go:400\n", "/*line :2*/", "/*line x.go:5:1*/", "/*line :90*/",
	"/* a\r\n b */", "// c\r\n",
}

var foldingRaws = []string{"`a`", "`a\nb`", "`\n`", "`a\r\nb`", "`\u4e16\n\U0001F600`"}

func foldingEdit(rng *rand.Rand, text string) string {
	switch rng.Intn(12) {
	case 0: // A line end after an opening bracket or a comma goes.
		i := at(rng, text, "{(,")
		if i >= 0 && i+1 < len(text) && text[i+1] == '\n' {
			return text[:i+1] + " " + text[i+2:]
		}
	case 1: // A line end before a closing bracket goes.
		i := at(rng, text, "})")
		j := strings.LastIndexByte(text[:max(i, 0)], '\n')
		if i >= 0 && j >= 0 && strings.TrimSpace(text[j:i]) == "" {
			return text[:j] + " " + text[i:]
		}
	case 2: // A line end comes after an opening bracket or a comma.
		if i := at(rng, text, "{(,"); i >= 0 {
			return text[:i+1] + "\n" + text[i+1:]
		}
	case 3: // A line end comes before a closing bracket.
		if i := at(rng, text, "})"); i >= 0 {
			return text[:i] + "\n" + text[i:]
		}
	case 4: // Every line ends with a carriage return too, or one does.
		if rng.Intn(2) == 0 {
			return strings.ReplaceAll(text, "\n", "\r\n")
		}
		if i := at(rng, text, "\n"); i >= 0 {
			return text[:i] + "\r" + text[i:]
		}
	case 5, 6: // A comment comes where a line starts or a blank stands.
		comment := foldingComments[rng.Intn(len(foldingComments))]
		set := "\n"
		if !strings.HasSuffix(comment, "\n") && rng.Intn(2) == 0 {
			set = " \t"
		}
		if i := at(rng, text, set); i >= 0 {
			return text[:i+1] + comment + text[i+1:]
		}
	case 7: // A string becomes a raw string.
		i := at(rng, text, "\"")
		if i < 0 {
			break
		}
		j := strings.IndexAny(text[i+1:], "\"\n")
		if j >= 0 && text[i+1+j] == '"' && !strings.Contains(text[i:i+1+j], "\\") {
			return text[:i] + foldingRaws[rng.Intn(len(foldingRaws))] + text[i+2+j:]
		}
	case 8: // A blank line comes or goes.
		i := at(rng, text, "\n")
		if i < 0 {
			break
		}
		if strings.HasPrefix(text[i:], "\n\n") {
			return text[:i] + text[i+1:]
		}
		return text[:i] + "\n" + text[i:]
	case 9: // A letter after a comment marker or a quote is another.
		letters := []string{"\u00e9", "\u4e16", "\U0001F600"}
		marker := []string{"// ", "\"", "/* "}[rng.Intn(3)]
		start := rng.Intn(len(text) + 1)
		if i := strings.Index(text[start:], marker); i >= 0 {
			i += start + len(marker)
			return text[:i] + letters[rng.Intn(len(letters))] + text[i:]
		}
	case 10: // A line is there twice.
		i := at(rng, text, "\n")
		j := strings.LastIndexByte(text[:max(i, 0)], '\n')
		if i >= 0 && j >= 0 {
			return text[:i] + text[j:i] + text[i:]
		}
	case 11: // The last line end goes.
		return strings.TrimSuffix(text, "\n")
	}
	return text
}

// foldingBreak is text after an edit that likely leaves no Go file.
func foldingBreak(rng *rand.Rand, text string) string {
	if text == "" {
		return text
	}
	i := rng.Intn(len(text))
	switch rng.Intn(4) {
	case 0:
		return text[:i]
	case 1:
		return text[:i] + "}" + text[i:]
	case 2:
		return text[:i] + "`" + text[i:]
	default:
		return text[:i] + "(" + text[i:]
	}
}
