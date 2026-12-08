package main

import (
	"hash/fnv"
	"math/rand"
	"sort"
	"strconv"
	"strings"

	"golang.org/x/mod/modfile"
	"golang.org/x/mod/module"
)

// The edits answer is what a go.mod file is after the edits that gopls
// makes. The question is the edits on one line and then the text. The
// fields of an edit are quoted and separated by tabs, and a bare ";" is
// between two edits:
//
//	"drop" path                     DropRequire, Cleanup
//	"replace" (old vers new vers)+  AddReplace for each four, Cleanup
//	"set" (path vers indirect)*     SetRequire
//	"set+cleanup" ...               SetRequire, Cleanup
//
// The answer is "panic", which is what SetRequire does with two versions
// of one path, or one line for each directive with its values and the
// tokens of its line, then the tree without its spans, then the formatted
// file. The requirements are in the order of their text, not of the
// list: SetRequire appends new ones in the order of a Go map. An entry
// that Go has cleared and Cleanup has not yet dropped is left out.
//
// Go panics when it is asked to drop or set requirements after it has
// cleared one and before Cleanup, so only the last edit of a question is
// a "set".

// editSeeds starts with the inputs of Go's own tests of SetRequire and
// SortBlocks.
var editSeeds = []string{
	"module m\nrequire (\n\tx.y/a v1.2.3 //indirect\n\tx.y/b v1.2.3\n\tx.y/c v1.2.3\n)\n",
	"module m\nrequire (\n\tx.y/b v1.2.3\n\n\tx.y/a v1.2.3\n\tx.y/d v1.2.3\n)\n",
	"module m\nrequire (\n\tx.y/a v1.2.3\n\tx.y/b v1.2.3 //\n\tx.y/c v1.2.3 //c\n\tx.y/d v1.2.3 //   c\n\tx.y/e v1.2.3 // indirect\n\tx.y/f v1.2.3 //indirect\n\tx.y/g v1.2.3 //\tindirect\n)\n",
	"module m\nrequire x.y/a v1.2.3\nrequire x.y/b v1.2.3\nrequire x.y/c v1.0.0 // not v1.2.3!\nrequire x.y/d v1.2.3 // comment kept\nrequire x.y/e v1.2.3 // comment kept\nrequire x.y/f v1.2.3 // indirect\nrequire x.y/g v1.2.3 // indirect\n",
	"module m\nrequire (\n\tx.y/a v1.0.0 // zero\n\tx.y/a v1.1.0 // one\n\tx.y/a v1.2.3 // two\n)\n",
	"module m\nrequire x.y/a v1.0.0 // zero\nrequire x.y/a v1.1.0 // one\nrequire x.y/a v1.2.3 // two\n",
	"module m\nexclude x.y/z v1.0.0 // a\nexclude x.y/z v1.0.0 // b\nexclude (\n\tx.y/w v1.1.0\n\tx.y/z v1.0.0 // c\n)\n",
	"module m\nreplace x.y/z v1.0.0 => ./a\nreplace x.y/z v1.1.0 => ./b\nreplace (\n\tx.y/z v1.0.0 => ./c\n)\n",
	"module m\n// block\nretract (\n\tv1.0.0 // one\n\tv1.0.0 // two\n)\nrequire x.y/a v1.2.3\n",
	"module m\nretract (\n\t[v1.2.0, v1.3.0]\n\t[v1.1.0, v1.3.0]\n\t[v1.1.0, v1.2.0]\n\tv1.0.0\n\tv1.1.0\n\tv1.2.0\n\tv1.3.0\n\tv1.4.0\n)\n",
	"module m\ngo 1.21\nexclude (\n\tb.example/m v0.9.0\n\ta.example/m v1.0.0\n\tb.example/m v0.10.0\n\tc.example/m v1.1.0\n\tb.example/m v0.11.0\n)\n",
	"module m\nexclude (\n\tb.example/m v0.9.0\n\ta.example/m v1.0.0\n\tb.example/m v0.10.0\n\tc.example/m v1.1.0\n\tb.example/m v0.11.0\n)\n",
	"module m\n\ngo 1.21\n\nrequire (\n\tx.y/a v1.2.3 // indirect\n\tx.y/b v1.2.3\n\tx.y/c v1.2.3 // indirect; c\n)\n",
	"module m\n// lead\nrequire (\n\t// about a\n\tx.y/a v1.2.3 // a\n) // tail\n",
	"module m\nrequire ( // open\n\tx.y/a v1.2.3\n\t// before close\n)\n",
	"module m\nrequire (\n\tx.y/a v1.2.3\n\n\t// about b\n\n\tx.y/b v1.2.3 // indirect;\n\n)\n\nrequire x.y/c v0.0.0-20260101120000-abcdef123456 // indirect; and more\n",
	"module m\nrequire x.y/a v1.2.3 // indirect;x\nrequire x.y/b v1.2.3 // indirect ; x\nrequire x.y/c v1.2.3 // x indirect; y\nrequire x.y/d v1.2.3 // indirect; indirect; z\nrequire x.y/e v1.2.3 //indirect;\n",
	"module \"m\"\nrequire \"x.y/a\" \"v1.2.3\"\nrequire (\n\t`x.y/b` v1.2\n)\n",
	"module m\nreplace x.y/a => ../a\nreplace x.y/a v1.0.0 => ./a1\nreplace (\n\tx.y/b => x.y/c v1.0.0\n\tx.y/a v1.2.3 => ./a2 // why\n)\n",
	"module m\nrequire x.y/a v1.2.3\nreplace x.y/a => ../a // local\n",
	"module m\nreplace (\n\tx.y/a => ../a\n\n\t// b is forked\n\tx.y/b v1.0.0 => x.y/fork v1.0.1\n)\nrequire x.y/a v1.2.3\nreplace x.y/z => ./z\n",
	"module m\ngo 1.20\nexclude (\n\tb.example/m v0.9.0\n\tb.example/m v0.10.0\n)\nrequire x.y/a v1.2.3\n",
	"module m\ntool (\n\tx.y/t\n\tx.y/t\n\tx.y/s\n)\nignore (\n\t./b\n\t./a\n\t./b\n)\ntool x.y/s\nignore ./a\n",
	"module m\ngodebug (\n\tb=1\n\ta=2\n)\ngodebug c=3\ntoolchain go1.27.0\n",
	"module m\n\nrequire x.y/a v1.2.3\n\nrequire (\n\tx.y/c v1.2.3 // indirect\n\tx.y/b v1.2.3 // indirect\n)\n\nrequire x.y/d v1.2.3\n",
	"require x.y/a v1.2.3\n", "module m\n", "", "replace x.y/a => ./a\n", "require ()\nreplace ()\nrequire x.y/a v1.2.3\n",
	"module m\nrequire (\n\tx.y/a v1.2.3\n)\nrequire (\n\tx.y/b v1.2.3\n\t// last\n)\nreplace (\n\tx.y/a => ./a\n)\n",
	"module m\n\nrequire x.y/a/v2 v2.0.0\n\nrequire gopkg.in/yaml.v3 v3.0.1 // indirect\n\nreplace x.y/a/v2 v2.0.0 => ../a\n",
	"require \"\" v1.0.0\nrequire x.y/a v1.0.0\nexclude \"\" v1.0.0\ngodebug =x\nretract \"\"\ntool \"\"\n",
	"require \"a b\" v1.0.0 // indirect\nreplace \"a b\" => \"./c d\"\nreplace x.y/a => ./a // one\n// two\nreplace x.y/a => ./b\n",
	"require x.y/a v1.2.3 // indirect\n// about b\nrequire x.y/b v1.2.3 // b\n",
	"require (\n\tx.y/a v1.2.3\n\tx.y/b v1.2.3\n) // tail\n\nreplace (\n\tx.y/a => ./a\n\t// last\n) // end\n",
}

// editSep is the field between two edits of a question. It has no
// quotes, and every other field has.
const editSep = ";"

// question is the edits ops, the fields of each quoted and editSep
// between two edits, of text.
func question(text string, ops ...[]string) string {
	var fields []string
	for i, op := range ops {
		if i > 0 {
			fields = append(fields, editSep)
		}
		for _, field := range op {
			fields = append(fields, strconv.Quote(field))
		}
	}
	return strings.Join(fields, "\t") + "\n" + text
}

// editCases are whole questions. Each tells a deliberate break in the
// Rust code from the code as it should be.
var editCases = []string{
	// A line added to a block with a comment after it, which the line
	// has when the block becomes a line.
	question("require ( ) // c\n", []string{"set+cleanup", "x.y/a", "v1.0.0", "true"}),
	// A replacement added after the last of its path, in the middle of a
	// block, and one that makes a block of two lines.
	question("replace (\n\tx.y/a v1.0.0 => ./a\n\tx.y/b => ./b\n\tx.y/a v1.1.0 => ./c\n\tx.y/d => ./d\n)\n", []string{"replace", "x.y/a", "v1.2.0", "./new", ""}),
	question("replace x.y/a v1.0.0 => ./a // one\n", []string{"replace", "x.y/a", "v1.1.0", "./b", ""}),
	// A block that becomes a line whose comments were not next to each
	// other.
	question("// a\nrequire (\n\t// b\n\tx.y/a v1.0.0\n\t// c\n\tx.y/b v1.0.0\n)\n", []string{"drop", "x.y/a"}),
	// Blocks that only the highest version of an interval, or the number
	// of tokens of a line, would sort another way.
	question("retract (\n\t[v1.0.0, v1.1.0]\n\t[v1.0.0, v1.2.0]\n)\nreplace (\n\tx.y/b => ./b\n\tx.y/a v1.0.0 => ./a\n)\n", []string{"set"}),
	// Excluded versions of one path that only their order as versions
	// sorts.
	question("go 1.21\nexclude (\n\tx.y/a v1.10.0\n\tx.y/a v1.9.0\n)\n", []string{"set"}),
	// A statement that goes before the module line.
	question("require x.y/a v1.0.0\nmodule m\ngo 1.21\n", []string{"drop", "x.y/a"}),
	// Directives that Cleanup takes for cleared, and ones it does not.
	question("replace \"\" => ./x\nretract [\"\", v1.0.0]\nretract [v1.0.0, \"\"]\nretract [\"\", \"\"]\nrequire x.y/a v1.0.0\n", []string{"drop", "x.y/a"}),
	// A line that was in a block keeps the blank line before it when its
	// version is set.
	question("require (\n\tx.y/b v1.0.0\n\n\tx.y/a v1.0.0\n)\n", []string{"drop", "x.y/b"}, []string{"set", "x.y/a", "v1.0.0", "true"}),
	// A requirement of the empty path is not added when another is
	// removed: Go forgets it with the one it clears.
	question("require x.y/a v1.0.0\n", []string{"set", "", "v1.0.0", "false"}),
	question("require x.y/a v1.0.0\n", []string{"set", "", "v1.0.0", "false", "x.y/a", "v1.0.0", "false"}),
	// Edits one after another on lines that the edits before them made.
	question("module m\n", []string{"set+cleanup", "x.y/a", "v1.0.0", "false", "x.y/b", "v1.0.0", "true"}, []string{"replace", "x.y/a", "", "./a", "", "x.y/a", "v1.0.0", "./b", ""}, []string{"drop", "x.y/a"}, []string{"set", "x.y/c", "v1.0.0", "false", "x.y/b", "v1.1.0", "false"}),
}

var (
	editPaths    = []string{"x.y/a", "x.y/b", "x.y/c", "x.y/h", "x.y/z", "new.example/r", "a b", "x//y", "(", "x.y/a/v2", "m"}
	editVersions = []string{"v1.2.3", "v1.0.0", "v1.1.0", "v0.0.0-20260101120000-abcdef123456", "v2.0.0+incompatible", "v9"}
	editTargets  = []string{"./local", "../up/dir", "x.y/fork", "/abs/dir", "./with space", "./a//b", "../a"}
	editLines    = []string{
		"require x.y/a v1.2.3", "require x.y/b v1.0.0 // indirect", "\tx.y/c v1.2.3", "\tx.y/a v1.1.0 // indirect; why",
		"replace x.y/a => ./a", "\tx.y/b v1.0.0 => ./b", "exclude x.y/a v1.0.0", "retract v1.0.0", "require (", ")", "replace (",
		"// note", "", "go 1.21", "\tx.y/d v1.2.3 //", "tool x.y/t", "exclude (", "\tx.y/a v1.0.0", "\tx.y/b v1.2.3 // b",
		"\t[v1.0.0, v1.1.0]", "retract (", "\tx.y/z => ./z", "ignore ./a", "godebug a=b",
	}
	editPlain = []string{
		" ", "\n", "\t", "v1.2.3", " v1.0.0", " => ", "(", ")", "require ", "replace ", "x.y/a", "x.y/b", "/v2", " // indirect",
		" // indirect; c", "indirect", ";", "//", "\n//\n", "../a", " ./b", "1", "0", ".", "\"", "\"a b\"", " (\n", "\n)\n", " // c\n", "\n\n",
	}
)

var editsMode = mode{
	seeds: append(editSeeds, editCases...), plain: editPlain, odd: ruleOdd, answer: editAnswer, lines: editLines, ask: editQuestions,
	sound: soundMod,
}

// soundMod reports whether text is a go.mod file that Parse reads.
func soundMod(text string) bool {
	_, err := modfile.Parse("go.mod", []byte(text), nil)
	return err == nil
}

func pick(random *rand.Rand, list []string) string {
	return list[random.Intn(len(list))]
}

// dropOp drops a requirement, mostly one that is there.
func dropOp(random *rand.Rand, f *modfile.File) []string {
	path := pick(random, editPaths)
	if len(f.Require) > 0 && random.Intn(5) > 0 {
		path = f.Require[random.Intn(len(f.Require))].Mod.Path
	}
	return []string{"drop", path}
}

// replaceOp adds one to three replacements, mostly of modules that have
// one. Go panics on an empty path that it has cleared before, so there
// is none.
func replaceOp(random *rand.Rand, f *modfile.File) []string {
	op := []string{"replace"}
	for range 1 + random.Intn(3) {
		old, oldVers := pick(random, editPaths), ""
		if len(f.Replace) > 0 && random.Intn(4) > 0 {
			r := f.Replace[random.Intn(len(f.Replace))]
			if r.Old.Path != "" {
				old = r.Old.Path
			}
			if random.Intn(4) == 0 {
				oldVers = r.Old.Version
			}
		} else if random.Intn(4) == 0 {
			oldVers = pick(random, editVersions)
		}
		newVers := ""
		if random.Intn(4) == 0 {
			newVers = pick(random, editVersions)
		}
		op = append(op, old, oldVers, pick(random, editTargets), newVers)
	}
	return op
}

// setOp sets the requirements. Half the time it is what gopls asks for:
// every requirement again, one of them with the other directness.
func setOp(random *rand.Rand, f *modfile.File, name string) []string {
	op := []string{name}
	flip := -1
	if len(f.Require) > 0 && random.Intn(2) == 0 {
		flip = random.Intn(len(f.Require))
	}
	versions := map[string]string{}
	for i, r := range f.Require {
		path, vers, indirect := r.Mod.Path, r.Mod.Version, r.Indirect
		if flip >= 0 {
			indirect = indirect != (i == flip)
		} else {
			switch random.Intn(8) {
			case 0:
				continue
			case 1:
				vers = pick(random, editVersions)
			case 2, 3:
				indirect = !indirect
			}
		}
		// Two versions of one path make SetRequire panic, which gopls
		// checks for first. Keep that rare.
		if seen, ok := versions[path]; ok && seen != vers && random.Intn(10) > 0 {
			continue
		}
		versions[path] = vers
		op = append(op, path, vers, strconv.FormatBool(indirect))
	}
	if flip < 0 {
		for range random.Intn(4) {
			path := pick(random, editPaths)
			vers, ok := versions[path]
			if !ok || random.Intn(12) == 0 {
				vers = pick(random, editVersions)
			}
			versions[path] = vers
			op = append(op, path, vers, strconv.FormatBool(random.Intn(2) == 0))
		}
	}
	return op
}

// readOps is the edits of the first line of a question.
func readOps(head string) [][]string {
	ops := [][]string{nil}
	for _, field := range strings.Split(head, "\t") {
		if field == editSep {
			ops = append(ops, nil)
			continue
		}
		value, err := strconv.Unquote(field)
		if err != nil {
			return nil
		}
		ops[len(ops)-1] = append(ops[len(ops)-1], value)
	}
	return ops
}

// isQuestion reports whether text is a question about a sound file.
func isQuestion(text string) bool {
	head, body, found := strings.Cut(text, "\n")
	if !found || !strings.HasPrefix(head, "\"") {
		return false
	}
	ops := readOps(head)
	for i, op := range ops {
		switch {
		case len(op) == 0:
			return false
		case op[0] == "drop" && len(op) == 2, op[0] == "replace" && len(op)%4 == 1, op[0] == "set+cleanup" && len(op)%3 == 1:
		case op[0] == "set" && len(op)%3 == 1 && i == len(ops)-1:
		default:
			return false
		}
	}
	return ops != nil && soundMod(body)
}

// editQuestions is the questions about text: one edit of each kind, and
// two or three edits one after another, when text is a sound go.mod
// file, and text itself when it is a question already. The edits depend
// on the text alone, so a new seed leaves the questions of the others
// as they were.
func editQuestions(text string) []string {
	if isQuestion(text) {
		return []string{text}
	}
	f, err := modfile.Parse("go.mod", []byte(text), nil)
	if err != nil {
		return nil
	}
	hash := fnv.New64a()
	hash.Write([]byte(text))
	random := rand.New(rand.NewSource(int64(hash.Sum64())))
	ops := [][]string{dropOp(random, f), replaceOp(random, f), setOp(random, f, "set"), setOp(random, f, "set+cleanup")}
	var questions []string
	for _, op := range ops {
		questions = append(questions, question(text, op))
	}
	var chain [][]string
	for range 1 + random.Intn(2) {
		before := [][]string{dropOp(random, f), replaceOp(random, f), setOp(random, f, "set+cleanup")}
		chain = append(chain, before[random.Intn(len(before))])
	}
	chain = append(chain, ops[random.Intn(len(ops))])
	return append(questions, question(text, chain...))
}

// apply makes the edits ops to f, and reports whether Go panicked.
func apply(f *modfile.File, ops [][]string) (panicked bool) {
	defer func() { panicked = recover() != nil }()
	for _, op := range ops {
		args := op[1:]
		switch op[0] {
		case "drop":
			f.DropRequire(args[0])
			f.Cleanup()
		case "replace":
			for ; len(args) >= 4; args = args[4:] {
				f.AddReplace(args[0], args[1], args[2], args[3])
			}
			f.Cleanup()
		case "set", "set+cleanup":
			var reqs []*modfile.Require
			for ; len(args) >= 3; args = args[3:] {
				reqs = append(reqs, &modfile.Require{
					Mod:      module.Version{Path: args[0], Version: args[1]},
					Indirect: args[2] == "true",
				})
			}
			f.SetRequire(reqs)
			if op[0] == "set+cleanup" {
				f.Cleanup()
			}
		}
	}
	return false
}

// directive writes one directive: its values, and the tokens of its line.
func directive(b *strings.Builder, name string, line *modfile.Line, values ...string) {
	if line == nil {
		return
	}
	b.WriteString(name)
	tokens(b, values)
	b.WriteString(" |")
	tokens(b, line.Token)
	b.WriteByte('\n')
}

// directives is every directive of f.
func directives(f *modfile.File) string {
	var b strings.Builder
	if f.Module != nil {
		directive(&b, "module", f.Module.Syntax, f.Module.Mod.Path)
	}
	if f.Go != nil {
		directive(&b, "go", f.Go.Syntax, f.Go.Version)
	}
	if f.Toolchain != nil {
		directive(&b, "toolchain", f.Toolchain.Syntax, f.Toolchain.Name)
	}
	for _, x := range f.Godebug {
		directive(&b, "godebug", x.Syntax, x.Key, x.Value)
	}
	var requires []string
	for _, x := range f.Require {
		var one strings.Builder
		directive(&one, "require", x.Syntax, x.Mod.Path, x.Mod.Version, strconv.FormatBool(x.Indirect))
		requires = append(requires, one.String())
	}
	sort.Strings(requires)
	b.WriteString(strings.Join(requires, ""))
	for _, x := range f.Exclude {
		directive(&b, "exclude", x.Syntax, x.Mod.Path, x.Mod.Version)
	}
	for _, x := range f.Replace {
		directive(&b, "replace", x.Syntax, x.Old.Path, x.Old.Version, x.New.Path, x.New.Version)
	}
	for _, x := range f.Retract {
		directive(&b, "retract", x.Syntax, x.Low, x.High)
	}
	for _, x := range f.Tool {
		directive(&b, "tool", x.Syntax, x.Path)
	}
	for _, x := range f.Ignore {
		directive(&b, "ignore", x.Syntax, x.Path)
	}
	return b.String()
}

// edited is the file of text after the edits ops.
func edited(text string, ops [][]string) string {
	f, err := modfile.Parse("go.mod", []byte(text), nil)
	if err != nil {
		panic(err)
	}
	if apply(f, ops) {
		return "panic"
	}
	var b strings.Builder
	b.WriteString(directives(f))
	tree(&b, f.Syntax, false)
	return b.String()
}

// editAnswer is what Go makes of a question.
func editAnswer(question string) string {
	head, text, _ := strings.Cut(question, "\n")
	ops := readOps(head)
	answer := edited(text, ops)
	// SetRequire adds lines in the order of a Go map. The answer must not
	// depend on it.
	for range 3 {
		if strings.Contains(head, "\"set") && edited(text, ops) != answer {
			panic("SetRequire gave two answers for " + strconv.Quote(question))
		}
	}
	return answer
}
