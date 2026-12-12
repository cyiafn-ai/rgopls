package main

import (
	"fmt"
	"math/rand"
	"os"
	"path/filepath"
	"sort"
	"strings"
)

// A reply is what a stand-in for the go command does when it is asked
// one thing: what it writes to its two streams, and how it ends. With
// kill it ends by that signal, sent to itself.
type reply struct {
	out, err string
	code     int
	kill     int
}

// A standIn is a go command that a session finds in its PATH. It
// answers the three questions gopls asks of a folder before it makes a
// view of it, and the two more it asks when it loads the packages of
// the view, each as told, and writes down every start: the working
// directory, the arguments and a few variables, with tabs between.
// Anything else it is asked fails.
type standIn struct {
	env, tags, version reply
	// What it says of the sizes of types, and of the packages.
	sizes, packages reply
	// The end of the path of a directory in which it tells another
	// Go environment and other release tags, and those two. Without
	// it, every folder of a session has the same Go.
	where               string
	envThere, tagsThere reply
	// A value of the variable EXTRA with which it tells that other
	// Go in every directory: the setting env of a folder chooses.
	extra string
	// What it says of the packages when its arguments fit a pattern,
	// the first that fits: gopls asks for the packages a change made
	// stale by their paths, and for those of one file by its name.
	asked []asked
	// Whether it runs go mod tidy, which gopls asks for when a view
	// works on packages: it changes nothing, says nothing and writes
	// nothing down, because gopls names a directory it makes up.
	tidies bool
}

// An asked is what a stand-in says of the packages when its
// arguments, with a space between each two, fit a pattern of the
// shell. With once it says so the first time only.
type asked struct {
	args string
	once bool
	reply
}

// For is s with the reply r to a list of packages whose arguments fit
// the pattern args, tried after the patterns s has.
func (s standIn) For(args string, r reply) standIn {
	s.asked = append(append([]asked{}, s.asked...), asked{args, false, r})
	return s
}

// Once is s with the reply r to the first list of packages whose
// arguments fit the pattern args, tried after the patterns s has.
func (s standIn) Once(args string, r reply) standIn {
	s.asked = append(append([]asked{}, s.asked...), asked{args, true, r})
	return s
}

// listed is the commands that give the reply of the first pattern
// that fits the arguments, ahead of what the stand-in says of the
// packages otherwise. A pattern that counts once leaves a file
// beside the notes when it has been used.
func (s standIn) listed() string {
	script := ""
	for i, a := range s.asked {
		act := a.act()
		if a.once {
			used := fmt.Sprintf(`"${0%%/*}/../used%d"`, i)
			act = `if [ ! -e ` + used + ` ]; then : > ` + used + `; ` + act + `; fi`
		}
		script += `case "$*" in ` + a.args + `) ` + act + ` ;; esac; `
	}
	return script
}

// The answers of a Go 1.27 on Linux.
var (
	goodEnv     = reply{out: `{"GO111MODULE":"","GOARCH":"amd64","GOCACHE":"/c","GOFLAGS":"","GOMODCACHE":"/m","GOOS":"linux","GOPATH":"/gp","GOPRIVATE":"","GOROOT":"/goroot","GOTOOLCHAIN":"local"}` + "\n"}
	goodTags    = reply{out: "[go1.1 go1.2 go1.26 go1.27]\n"}
	goodVersion = reply{out: "go version go1.27.0 linux/amd64\n"}
	goodSizes   = reply{out: "amd64 gc\n"}
)

// shell is text as one word of a shell script.
func shell(text string) string {
	return "'" + strings.ReplaceAll(text, "'", `'\''`) + "'"
}

// workspace stands, in what a reply prints, for the directory of the
// session as the stand-in finds it from its own place.
const workspace = "$WS"

// here stands, in what a reply prints, for the directory the stand-in
// runs in: gopls asks for the packages of a module by the path of
// its directory, and the go command names a package after a query it
// cannot answer.
const here = "$HERE"

// act is the commands of a script that give r. They are builtins of
// the shell, because the PATH has nothing but the stand-in.
func (r reply) act() string {
	end := fmt.Sprintf("exit %d", r.code)
	if r.kill != 0 {
		end = fmt.Sprintf("kill -%d $$", r.kill)
	}
	out := strings.ReplaceAll(shell(r.out), workspace, `'"${0%/*}/../ws"'`)
	out = strings.ReplaceAll(out, here, `'"$PWD"'`)
	return fmt.Sprintf("printf '%%s' %s; printf '%%s' %s >&2; %s", out, shell(r.err), end)
}

// there is the commands that give r in the directory s.where and
// with the variable EXTRA at s.extra, ahead of what the stand-in does
// otherwise, and nothing for a stand-in that knows one Go.
func (s standIn) there(r reply) string {
	script := ""
	if s.where != "" {
		script += `case "$PWD" in *` + shell(s.where) + `) ` + r.act() + ` ;; esac; `
	}
	if s.extra != "" {
		script += `case "${EXTRA-}" in ` + shell(s.extra) + `) ` + r.act() + ` ;; esac; `
	}
	return script
}

// script is the stand-in as a shell script. It keeps its notes in the
// file golog beside the directory it is in, and writes each with one
// call, because gopls starts two commands at a time when it loads.
// What it is asked shows in an argument, wherever the flags of a
// setting put it.
//
// gopls hands the text of each open file that is not saved to the go
// command in files of a directory it makes up, which the flag -overlay
// names by a file of JSON: the paths of the files, sorted, each with
// where its text is. The notes have the paths and the texts instead,
// with \n for the end of a line.
func (s standIn) script() string {
	tidy := ""
	if s.tidies {
		tidy = `case "$1 $2" in "mod tidy") exit 0 ;; esac
`
	}
	return `#!/bin/sh
` + tidy + `tab=$(printf '\t')
line=$PWD
asked=$1
for arg in "$@"; do
case "$arg" in
-overlay=*)
IFS= read -r rest < "${arg#-overlay=}"
rest=${rest#'{"replace":{"'}
arg=-overlay=
while [ "${rest#*'":"'}" != "$rest" ]; do
file=${rest%%'":"'*}
rest=${rest#*'":"'}
text=
while IFS= read -r part; do text="$text$part\\n"; done < "${rest%%'"'*}"
arg="$arg$file=$text$part;"
rest=${rest#*'"'}
rest=${rest#',"'}
done ;;
esac
line="$line$tab$arg"
case "$1 $arg" in
"list {{context.ReleaseTags}}") asked=tags ;;
"list {{context.GOARCH}} {{context.Compiler}}") asked=sizes ;;
"list -json"*) asked=packages ;;
esac
done
printf '%s\t|\tGO111MODULE=%s\tGOFLAGS=%s\tGOWORK=%s\tGOPROXY=%s\tEXTRA=%s\n' "$line" "${GO111MODULE-unset}" "${GOFLAGS-unset}" "${GOWORK-unset}" "${GOPROXY-unset}" "${EXTRA-unset}" >> "${0%/*}/../golog"
case "$asked" in
env) ` + s.there(s.envThere) + s.env.act() + ` ;;
version) ` + s.version.act() + ` ;;
tags) ` + s.there(s.tagsThere) + s.tags.act() + ` ;;
sizes) ` + s.sizes.act() + ` ;;
packages) ` + s.listed() + s.packages.act() + ` ;;
*) printf 'go: the stand-in has no %s\n' "$1" >&2; exit 2 ;;
esac
`
}

// tool is the step that puts a stand-in for the go command in the PATH
// of a session. It comes first.
func tool(s standIn) step { return step{tool: true, body: s.script()} }

// install writes the stand-in of steps, if they have one, as the
// program go in the directory bin.
func install(bin string, steps []step) {
	for _, st := range steps {
		if st.tool {
			if err := os.WriteFile(filepath.Join(bin, "go"), []byte(st.body), 0o755); err != nil {
				panic(err)
			}
		}
	}
}

// loads says whether the notes of a stand-in hold a command that only
// a load of packages starts.
func loads(notes string) bool { return strings.Contains(notes, "{{context.GOARCH}}") }

// notes is what the stand-in of a session wrote down, with $DIR for
// the directory ws of the session. gopls asks go env for its variables
// in the order of a Go map, so they are sorted here. When it loads
// packages it starts two commands at a time, and goes on to the next
// folder meanwhile, so the notes of a session with a load are sorted
// too.
func notes(home, ws string) string {
	text, err := os.ReadFile(filepath.Join(home, "golog"))
	if err != nil {
		return ""
	}
	lines := strings.SplitAfter(strings.ReplaceAll(string(text), ws, place), "\n")
	for i, line := range lines {
		words := strings.Split(line, "\t")
		if len(words) > 3 && words[1] == "env" && words[2] == "-json" {
			end := 3
			for end < len(words) && words[end] != "|" {
				end++
			}
			sort.Strings(words[3:end])
			lines[i] = strings.Join(words, "\t")
		}
	}
	if loads(string(text)) {
		sort.Strings(lines)
	}
	return strings.Join(lines, "")
}

// goenvSeeds are sessions with a go command that does not get as far
// as telling gopls the Go environment of a folder, so gopls has no
// view of it, as when there is no go command.
func goenvSeeds() [][]step {
	const a = "package a\n"
	stop := call("s", "shutdown")
	here := folder("file://"+place, "here")
	sub := folder("file://"+place+"/sub", "sub")
	in := func(s standIn, members string, steps ...step) []step {
		first := []step{tool(s), call("i", "initialize", "{"+members+`"capabilities":{}}`), initialized}
		return append(first, steps...)
	}
	one := `"workspaceFolders":[` + here + `],`
	failing := func(s standIn) []step { return in(s, one, opened(1, "a.go", "go", 1, a), stop) }
	fails := reply{err: "go: no such thing\n", code: 1}
	env := func(r reply) standIn { return standIn{env: r, tags: goodTags, version: goodVersion} }
	tags := func(r reply) standIn { return standIn{env: goodEnv, tags: r, version: goodVersion} }
	return [][]step{
		// go env fails, with what it wrote to its standard error.
		failing(env(reply{out: goodEnv.out, err: "go: env is broken\nreally\n", code: 3})),
		failing(env(reply{kill: 9})),
		failing(env(reply{err: "dying\n", kill: 15})),
		// go env prints what is no JSON, or no map of strings.
		failing(env(reply{out: "not json\n"})),
		failing(env(reply{})),
		failing(env(reply{out: " \n\t"})),
		failing(env(reply{out: `{"GOOS":5,"GOARCH":"amd64"}`})),
		failing(env(reply{out: `["GOOS"]`})),
		failing(env(reply{out: goodEnv.out + "{}"})),
		failing(env(reply{out: `{"GOOS":"linux"`})),
		// A variable that is missing or null is empty, and the last of
		// two counts: gopls goes on to the release tags.
		failing(standIn{env: reply{out: "null"}, tags: fails, version: goodVersion}),
		failing(standIn{env: reply{out: `{"GOOS":null,"GOOS":"plan9","OTHER":"x"}`, err: "warned\n"}, tags: fails, version: goodVersion}),
		// The release tags: the command fails, or prints no list, or a
		// list without a tag that has a number.
		failing(tags(fails)),
		failing(tags(reply{out: "hello\n"})),
		failing(tags(reply{out: "x\n"})),
		failing(tags(reply{})),
		failing(tags(reply{out: "[]\n"})),
		failing(tags(reply{out: "[go1.x devel go2.5 \"q\"]\n"})),
		failing(tags(reply{out: "[go1.1 go1.27]\n", code: 1})),
		// go version fails. What it prints is not looked at.
		failing(standIn{env: goodEnv, tags: goodTags, version: fails}),
		failing(standIn{env: goodEnv, tags: reply{out: "[go1.1 go1.+5 nogo]\n"}, version: reply{out: "go version go1.27.0 linux/amd64\n", code: 7}}),
		// Each folder is asked about, in its own directory. A directory
		// that is not there is not: the command does not start.
		in(env(fails), `"workspaceFolders":[`+here+","+sub+","+folder("file://"+place+"/missing", "missing")+`],`, stop),
		in(env(fails), "", opened(1, "sub/a.go", "go", 1, a), opened(2, "missing/b.go", "go", 1, a), opened(3, "b.txt/c.go", "go", 1, a), stop),
		in(tags(fails), "", moved(1, here+","+sub, ""), moved(2, here, ""), stop),
		// A folder without a path, which an empty URI names, is asked
		// about where gopls runs.
		in(tags(fails), "", moved(1, folder("", "nameless"), ""), stop),
		// The setting env adds to the variables of every command.
		in(tags(fails), one+`"initializationOptions":{"env":{"GOFLAGS":"-mod=mod","GO111MODULE":"on","EXTRA":"x y","GOWORK":"off"}},`, stop),
		in(standIn{env: goodEnv, tags: goodTags, version: fails}, one+`"initializationOptions":{"env":{"GO111MODULE":"auto","PATH":"/nowhere"}},`, stop),
		// So do the settings an editor gives for the folder alone.
		{tool(tags(fails)), call("i", "initialize", "{"+one+`"initializationOptions":{"env":{"EXTRA":"session","GOFLAGS":"-x"}},"capabilities":{"workspace":{"configuration":true}}}`),
			initialized, result(1, `[{"env":{"EXTRA":"folder","GOWORK":"/w/go.work"}}]`), stop},
		// A session that was shut down asks the command all the same,
		// and then has no view of the folder whatever it answers.
		in(standIn{env: goodEnv, tags: goodTags, version: goodVersion}, "", stop, opened(3, "sub/a.go", "go", 1, a), opened(4, "a.go", "go", 1, a)),
		in(standIn{env: reply{out: "{}"}, tags: reply{out: "[go1.-4 x]\n"}, version: reply{}}, "", note("shutdown"), moved(5, here, "")),
	}
}

// What a go command may print for each of the three questions: answers
// gopls takes, and answers it cannot read. Whatever go version prints
// is taken.
var (
	takenEnvs = []string{goodEnv.out, goodEnv.out, "null", "{}", `{"GOOS":"linux","GOARCH":"arm64","GOPATH":"/gp"}`,
		"\n" + goodEnv.out + "\n", `{"GOOS":null,"GOOS":"plan9","OTHER":"x"}`}
	otherEnvs = []string{"", " \n\t", "nonsense", `{"GOOS":1}`, `{"GOOS":"linux"} x`, `{"GOOS":{}}`, "[]", `"text"`, "7",
		`{"GOOS":"a","GOOS":"b"`}
	takenTags = []string{goodTags.out, goodTags.out, "[go1.1 go1.27]", "[go1.-4 x]\n", "[go1.5rc1]\n", "[go1.1\tgo1.2\n\n", "xgo1.+7yz"}
	otherTags = []string{"", "x", "[]", "[]\n", "[a b c]\n", "[go1.99999999999999999999]\n", "hello world\n",
		"[go1.x go2.5]\n", "[go1. go1.+ -go1.3]\n"}
	versions = []string{goodVersion.out, "", "gibberish\n"}
)

// randomStandIn is a go command that does not tell the Go environment
// of a folder, so that no session with it gets a view: one of its
// three answers, drawn at random, is none, because the command fails
// or prints what gopls cannot read. The others are taken.
func randomStandIn(rng *rand.Rand) standIn {
	noise := []string{"", "", "noise\n"}
	taken := func(outs []string) reply { return reply{out: pick(rng, outs), err: pick(rng, noise)} }
	none := func(good string, unread []string) reply {
		switch roll := rng.Intn(6); {
		case roll < 3 && len(unread) > 0:
			return reply{out: pick(rng, unread), err: pick(rng, noise)}
		case roll < 5:
			return reply{out: good, err: pick(rng, []string{"", "go: broken\n", "a\nb"}), code: 1 + rng.Intn(3)}
		default:
			return reply{err: pick(rng, []string{"", "killed\n"}), kill: []int{9, 15, 2, 1}[rng.Intn(4)]}
		}
	}
	s := standIn{env: taken(takenEnvs), tags: taken(takenTags), version: taken(versions)}
	switch rng.Intn(3) {
	case 0:
		s.env = none(goodEnv.out, otherEnvs)
	case 1:
		s.tags = none(goodTags.out, otherTags)
	default:
		s.version = none(goodVersion.out, nil)
	}
	return s
}

// randomStart is how a session with a go command starts: with the
// command, and most often with an editor that names folders and with
// the notification after which gopls asks the command about them. What
// follows then finds a server that asks about every folder it is told
// of.
func randomStart(rng *rand.Rand) []step {
	first := []step{tool(randomStandIn(rng))}
	if rng.Intn(6) == 0 {
		return first
	}
	uris := []string{"file://" + place, in("sub"), in("sub"), in("missing"), in("b.txt"), "file://" + place + "/"}
	list := make([]string, rng.Intn(3))
	for i := range list {
		list[i] = folder(pick(rng, uris), "f")
	}
	members := `"workspaceFolders":[` + strings.Join(list, ",") + `],`
	if len(list) == 0 && rng.Intn(2) == 0 {
		members = fmt.Sprintf(`"rootUri":%q,`, pick(rng, uris))
	}
	members += pick(rng, []string{"", "", "", `"initializationOptions":{"env":{"GO111MODULE":"on"}},`,
		`"initializationOptions":{"env":{"GOFLAGS":"-mod=mod","EXTRA":"x y"}},`,
		`"initializationOptions":{"env":{"GOWORK":"off","PATH":"/nowhere"}},`})
	return append(first, call("i", "initialize", "{"+members+`"capabilities":{}}`), initialized)
}
