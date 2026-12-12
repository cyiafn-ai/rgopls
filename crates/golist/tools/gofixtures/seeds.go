package main

import (
	_ "embed"
	"fmt"
	"path/filepath"
	"strings"
)

// seedFiles are the files of seeds by name, in the order of the seeds:
// see the head of seeds.txt for how one is written.
var seedFiles = []struct{ name, text string }{
	{"seeds", seedText}, {"outside", outsideText}, {"work", workText}, {"files", filesText},
	{"godebug", godebugText}, {"replace", replaceText}, {"unpruned", unprunedText},
	{"lines", linesText}, {"exclude", excludeText}, {"depmod", depmodText},
	{"vendor", vendorText}, {"gopath", gopathText},
}

//go:embed seeds.txt
var seedText string

//go:embed outside.txt
var outsideText string

//go:embed work.txt
var workText string

//go:embed files.txt
var filesText string

//go:embed godebug.txt
var godebugText string

//go:embed replace.txt
var replaceText string

//go:embed unpruned.txt
var unprunedText string

//go:embed lines.txt
var linesText string

//go:embed exclude.txt
var excludeText string

//go:embed depmod.txt
var depmodText string

//go:embed vendor.txt
var vendorText string

//go:embed gopath.txt
var gopathText string

const gomod = "module example.com/m\n\ngo 1.27\n"

// seeds reads the seeds of the file named only, or of every file when
// the name is empty.
func seeds(only string) []input {
	var inputs []input
	for _, f := range seedFiles {
		if only == "" || only == f.name {
			inputs = append(inputs, seedsOf(f.text)...)
		}
	}
	if len(inputs) == 0 {
		check(fmt.Errorf("no file of seeds is named %q", only))
	}
	return inputs
}

// seedsOf reads the seeds that text spells.
func seedsOf(text string) []input {
	var inputs []input
	for _, text := range strings.Split(text, "\n==== ")[1:] {
		head, body, _ := strings.Cut(text, "\n")
		head, declined, _ := strings.Cut(head, " declined=")
		declined = strings.ReplaceAll(declined, "$C", filepath.Join(*work, "k0", "mc"))
		declined = strings.ReplaceAll(declined, "$R", filepath.Join(*work, "k0"))
		words := strings.Fields(head)
		in := input{goos: "linux", goarch: "amd64", mode: "on", cwd: words[0], declined: declined}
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
			case isOption && key == "mode":
				in.mode = value
			case isOption && key == "work":
				in.gowork = strings.ReplaceAll(value, "$R", filepath.Join(*work, "k0"))
			case isOption && key == "proxy":
				in.goproxy = value
			default:
				word = strings.ReplaceAll(word, "$M", filepath.Join(*work, "k0", "m"))
				word = strings.ReplaceAll(word, "$R", filepath.Join(*work, "k0"))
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
			content := f.content
			if base := filepath.Base(path); base == "go.work" || base == "go.mod" {
				content = strings.ReplaceAll(content, "$R", filepath.Join(*work, "k0"))
			}
			in.files = append(in.files, file{path, content})
		}
		if !hasMod && in.mode == "on" {
			in.files = append([]file{{"m/go.mod", gomod}}, in.files...)
		}
		in.files = withModuleCache(in.files)
		inputs = append(inputs, in)
	}
	return inputs
}
