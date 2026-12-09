package cache

// This file is not part of gopls. tools/gofixtures/record.sh of rgopls
// copies it into a copy of gopls's internal/cache package, where it can
// make a snapshot that answers about the text of one file.

// RgoplsParsing returns a snapshot that can parse a file and do nothing
// else: it has no folder, no packages and no go command. What the
// package golang answers about the syntax of a file needs no more.
func RgoplsParsing() *Snapshot {
	return &Snapshot{view: &View{parseCache: newParseCache(0)}}
}
