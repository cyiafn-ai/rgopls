package main

import (
	"math/rand"
	"strings"
)

// What a session whose folders come and go draws from: the folders,
// each with files the editor may name, and what the editor answers
// when gopls asks for its settings. The answers of one session are
// mostly the same two, so that the settings of a folder often are
// what they were. The editor never refuses to answer: a folder
// without settings gets no view, and the session must know which
// folder has one.
var (
	moveWorlds = []fileWorld{
		{[]string{"mod"}, []string{"mod/a.go", "mod/b.go", "mod/p/c.go", "mod/go.mod", "b.txt"}},
		{[]string{"sub"}, []string{"sub/x.go", "sub/y.go"}},
		{[]string{"work"}, []string{"work/m/m.go", "work/m/n.go"}},
		{[]string{"nomod"}, []string{"nomod/x.go", "nomod/go.mod"}},
	}
	moveAnswers = []string{
		`"result":null`, `"result":[{}]`, `"result":[null]`, `"result":[{"buildFlags":["-x"]}]`, `"result":[{"buildFlags":[]}]`,
		`"result":[{"analyses":{}}]`, `"result":[{"gofumpt":true}]`, `"result":[{"env":{"EXTRA":"1"}}]`, `"result":[{"env":{}}]`,
		`"result":[{"hoverKind":"x","buildFlags":["-y"]}]`, `"result":[{"diagnosticsDelay":"30ms"}]`, `"result":[{"zeroConfig":false}]`,
	}
)

// movedSession is a session in which folders with views go and come,
// files are open meanwhile, and the editor says that its settings
// changed. It has one view at most at any time: with two, which of
// them gopls loads and diagnoses first differs from run to run.
func movedSession(rng *rand.Rand) []step {
	world := moveWorlds[rng.Intn(len(moveWorlds))]
	home := world.folders[0]
	s := standIn{env: goodEnv, tags: reply{out: pick(rng, loadTags)}, version: goodVersion,
		sizes: fileSizes[rng.Intn(len(fileSizes))], packages: loadPackages[rng.Intn(len(loadPackages))]}
	options := `"diagnosticsDelay":"` + pick(rng, fileDelays) + `"`
	if rng.Intn(4) == 0 {
		options += `,"verboseWorkDoneProgress":true`
	}
	// An editor that answers questions about its settings is asked
	// for those of each folder that gets a view, and what is sent
	// while gopls waits is not recorded. So it answers after every
	// step, as often as a step can ask.
	caps, asked := "{}", []step{}
	if rng.Intn(4) > 0 {
		caps = `{"workspace":{"configuration":true}}`
		usual := []string{pick(rng, moveAnswers), pick(rng, moveAnswers)}
		asked = make([]step, 2)
		for i := range asked {
			asked[i] = answering(usual[i])
		}
	}
	answers := func() []step {
		given := append([]step(nil), asked...)
		for i := range given {
			if rng.Intn(4) == 0 {
				given[i] = answering(pick(rng, moveAnswers))
			}
		}
		return given
	}
	// The folder that has a view, if one has.
	view := home
	folders := folder(in(home), home)
	if rng.Intn(5) == 0 {
		view, folders = "", ""
	}
	steps := []step{tool(s), call("i", "initialize", `{"workspaceFolders":[`+folders+`],"initializationOptions":{`+options+`},"capabilities":`+caps+`}`), initialized}
	steps = append(steps, answers()...)
	version := map[string]int{}
	list := func(name string) string { return folder(in(name), strings.Trim(name, "/")) }
	event := func(id any) (step, bool) {
		name := pick(rng, world.files)
		switch roll := rng.Intn(20); {
		case roll < 4:
			// A file that is opened while no folder has a view
			// brings a view of its directory, which is diagnosed
			// while the file is taken in: what is told first
			// differs from run to run. The seeds have such files.
			if view == "" {
				return step{}, false
			}
			version[name] = 1
			lang := "go"
			if strings.HasSuffix(name, "go.mod") {
				lang = "go.mod"
			}
			text := pick(rng, fileTexts)
			for strings.Contains(text, "ignore") || strings.Contains(text, "linux") {
				text = pick(rng, fileTexts)
			}
			if lang == "go.mod" {
				text = pick(rng, moduleTexts)
			}
			return opened(id, name, lang, 1, text), true
		case roll < 7:
			version[name]++
			return edited(id, name, version[name], whole(pick(rng, fileTexts[:7]))), true
		case roll < 8:
			return shut(id, name), true
		case roll < 12:
			gone := home
			if rng.Intn(5) == 0 {
				gone = pick(rng, []string{"mod", "sub", home + "/", "nosuch"})
			}
			if gone == view {
				view = ""
			}
			return moved(id, "", list(gone)), true
		case roll < 15:
			// A second view would race with the first.
			if view != "" {
				return step{}, false
			}
			view = home
			if rng.Intn(4) == 0 {
				view = pick(rng, []string{"mod", "sub", "nomod"})
			}
			return moved(id, list(view), ""), true
		case roll < 16:
			// The folder goes and comes in one notification.
			if view != home {
				return step{}, false
			}
			return moved(id, list(home), list(home)), true
		default:
			return call(id, "workspace/didChangeConfiguration", `{"settings":null}`), true
		}
	}
	id := 10
	for n := 3 + rng.Intn(7); n > 0; n-- {
		id++
		var named any = id
		if rng.Intn(4) == 0 {
			named = nil
		}
		st, ok := event(named)
		if !ok {
			continue
		}
		steps = append(append(steps, st), answers()...)
	}
	if rng.Intn(3) > 0 {
		steps = append(steps, call("s", "shutdown"))
		if st, ok := event(99); ok && rng.Intn(3) == 0 {
			steps = append(append(steps, st), answers()...)
		}
	}
	return steps
}
