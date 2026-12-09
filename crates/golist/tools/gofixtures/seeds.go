package main

import (
	_ "embed"
	"path/filepath"
	"strings"
)

// seedText holds the seeds: see the head of seeds.txt for how one is
// written.
//
//go:embed seeds.txt
var seedText string

const gomod = "module example.com/m\n\ngo 1.27\n"

// seeds reads seeds.txt.
func seeds() []input {
	var inputs []input
	for _, text := range strings.Split(seedText, "\n==== ")[1:] {
		head, body, _ := strings.Cut(text, "\n")
		head, declined, _ := strings.Cut(head, " declined=")
		declined = strings.ReplaceAll(declined, "$C", filepath.Join(*work, "k0", "mc"))
		words := strings.Fields(head)
		in := input{goos: "linux", goarch: "amd64", cwd: words[0], declined: declined}
		for _, word := range words[1:] {
			key, value, isOption := strings.Cut(word, "=")
			switch {
			case word == "cgo":
				in.cgo = true
			case word == "old":
				in.old = true
			case word == "test":
				in.tests = true
			case isOption && key == "goos":
				in.goos = value
			case isOption && key == "goarch":
				in.goarch = value
			case isOption && key == "tags":
				in.tags = value
			default:
				word = strings.ReplaceAll(word, "$M", filepath.Join(*work, "k0", "m"))
				word = strings.ReplaceAll(word, "$C", filepath.Join(*work, "k0", "mc"))
				in.patterns = append(in.patterns, strings.ReplaceAll(word, "$G", filepath.Join(*work, "goroot")))
			}
		}
		hasMod := false
		for _, f := range parse(strings.TrimSuffix(body, "\n") + "\n") {
			path := "m/" + f.path
			if rest, isRooted := strings.CutPrefix(f.path, "/"); isRooted {
				path = rest
			}
			hasMod = hasMod || path == "m/go.mod"
			in.files = append(in.files, file{path, f.content})
		}
		if !hasMod {
			in.files = append([]file{{"m/go.mod", gomod}}, in.files...)
		}
		in.files = withModuleCache(in.files)
		inputs = append(inputs, in)
	}
	return inputs
}
