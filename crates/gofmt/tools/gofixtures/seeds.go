package main

// written are texts for what the tests of Go do not reach: each was the
// shortest text on which a deliberate mistake in the port showed.
var written = []string{
	"package p\n",
	"//go:build a b\n\npackage p\n",
	"//go:build a &&\n\npackage p\n",
}
