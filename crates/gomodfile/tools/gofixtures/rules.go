package main

import (
	"fmt"
	"strings"

	"golang.org/x/mod/modfile"
)

// The rules answer is what modfile.Parse makes of the text as a go.mod
// file, then what modfile.ParseWork makes of it as a go.work file, and
// then what modfile.ParseLax makes of it, the reading of the go.mod file
// of a dependency. Each part is its errors, one per line with the position, the message
// gopls shows (Err.Error()) and the whole text (Error()), or one line for
// each directive with its values and the place of its line, and then the
// formatted file, which shows how Parse rewrote the tokens.

var ruleSeeds = []string{
	"module example.com/m\n\ngo 1.27\n\ntoolchain go1.27.0\n\nrequire (\n\tgolang.org/x/mod v0.41.0\n\tgolang.org/x/tools v0.51.1-0.20261014163302-24a65270771e // indirect\n)\n",
	"module \"example.com/m\"\n", "module m // Deprecated: use n\n", "// Deprecated: a\n// b\n//\n// c\nmodule m\n",
	"//\n//\n// Deprecated: x  \n//\n// y\nmodule m\n", "// a\n//\n//Deprecated:  b\nmodule m // c\n", "// Deprecated: a\nmodule (\n\tm\n)\n",
	"// Deprecated: a\nmodule (\n\t// Deprecated: b\n\tm\n)\n", "// x Deprecated: a\n// Deprecated: b\nmodule m\n",
	"module m\nmodule n\n", "module\nmodule m\n", "module a b\n", "module (\n\tm\n)\n", "module 'm'\n", "module `m`\n", "module \"m\n",
	"module \"a b\"\n", "module \"a\\tb\"\n", "module \"a//b\"\n", "module \"\"\n", "module \"(\"\n", "module \"a(\"\n", "module \"\\x41\\u00e9\"\n",
	"module \"\\xff\"\n", "module a\"b\n", "module \"a\"b\n", "module m\xff\n",
	"require x.y/z v1.2.3\n", "require x.y/z/v2 v2.0.0\n", "require x.y/z v2.0.0+incompatible\n", "require x.y/z/v2 v1.0.0\n",
	"require x.y/z v2.0.0\n", "require gopkg.in/yaml.v2 v2.4.0\n", "require gopkg.in/yaml.v1 v0.0.0-20200101000000-abcdefabcdef\n",
	"require \"x.y/z\" \"v1.2.3\"\n", "require x.y/z v1.2\n", "require x.y/z v1\n", "require x.y/z v1.2.3+meta\n", "require x.y/z 1.2.3\n",
	"require x.y/z v1.2.3-pre.1+b\n", "require x.y/z 'v1.2.3'\n", "require x.y/z \"v1.2.3\n", "require x.y/z \"v1.2\"\n", "require x.y/z\n",
	"require x.y/z v1.2.3 v1.2.4\n", "require \"x y\" v1.0.0\n", "require \"\" v1.0.0\n", "require \"\" v1\"\n", "require x.y/z v1.0.0\xff\n",
	"require x.y/z/v1 v1.0.0\n", "require x.y/z/v0 v0.1.0\n", "require x.y/z/v2.1 v2.1.0\n", "require gopkg.in/yaml v1.0.0\n",
	"require gopkg.in/yaml.v2-unstable v2.0.0\n", "require gopkg.in/yaml.v0 v0.1.0\n", "require gopkg.in/yaml.v1 v1.0.0\n",
	"require gopkg.in/yaml.v1-unstable v0.0.0-1\n", "require gopkg.in/yaml.v01 v1.0.0\n", "require x.y/v2 v2.0.0\n", "require v2 v2.0.0\n",
	"require x.y/z/v10 v10.0.0\n", "require x.y/z/v2 v2.0.0+incompatible\n", "require x.y/z v0.0.0-20200101000000-abcdefabcdef\n",
	"require x.y/z v1.2.3 // indirect\n", "require x.y/z v1.2.3 //indirect\n", "require x.y/z v1.2.3 // indirect; why\n",
	"require x.y/z v1.2.3 // indirectly\n", "require x.y/z v1.2.3 // indirect why\n", "require x.y/z v1.2.3 //\xc2\xa0indirect\xe3\x80\x80\n",
	"require x.y/z v1.2.3 // indirect;\n", "require x.y/z v1.2.3 // indirect; \n", "require (\n\tx.y/z v1.2.3 // indirect\n) // indirect\n",
	"exclude x.y/z v1.2.3\n", "exclude (\n\tx.y/z v1.2.3\n\tx.y/w/v3 v3.0.0\n)\n", "exclude x.y/z\n", "exclude x.y/z/v3 v2.0.0\n",
	"replace x.y/z => ../z\n", "replace x.y/z v1.2.3 => x.y/w v1.3.0\n", "replace x.y/z => x.y/w\n", "replace x.y/z => x.y/w@v1\n",
	"replace x.y/z => ./a v1.0.0\n", "replace x.y/z => .\\a\n", "replace x.y/z => C:\\a\n", "replace x.y/z => /abs\n", "replace x.y/z => c:\n",
	"replace x.y/z v1 v2 => a b\n", "replace (\n\tx.y/z => ../z\n\tx.y/w v1.0.0 => x.y/v v1.0.1\n)\n", "replace x.y/z => .\n", "replace x.y/z => ..\n",
	"replace x.y/z => ..a\n", "replace x.y/z => \"../a b\"\n", "replace x.y/z/v2 v1.0.0 => ../a\n", "replace x.y/z/v1 => ../a\n", "replace => ../a\n",
	"replace x.y/z =>\n", "replace x.y/z ../a\n", "replace x.y/z => x.y/w v1\n", "replace x.y/z v1.2 => x.y/w v1.3\n", "replace x.y/z => => a\n",
	"replace \"x.y/z\" \"v1.0.0\" => \"x.y/w\" \"v1.0.0\"\n", "replace 'x' => ../a\n", "replace x => '../a'\n", "replace x.y/z bad => ../a\n",
	"replace x.y/z => x.y/w bad\n", "replace x.y/z => \\a\n", "replace x.y/z => ..\\a v1.0.0\n",
	"retract v1.0.0\n", "retract [v1.0.0, v1.1.0]\n", "retract [v1.0.0, v1.1.0] // why\n",
	"// block\nretract (\n\tv1.0.0\n\t// line\n\t[v1.1.0, v1.2.0]\n)\n", "retract [v1.0.0 v1.1.0]\n", "retract [v1.0.0,\n", "retract v1.0.0 x\n",
	"retract (\n", "retract \"v1.0.0\"\n", "retract v1\n", "retract\n", "retract [\n", "retract [v1.0.0\n", "retract [v1.0.0,v1.1.0\n",
	"retract [v1.0.0, v1.1.0] x\n", "retract [ v1.0.0 , v1.1.0 ]\n", "retract 'v1'\n", "retract [v1.0.0, 'v1']\n", "retract \"a b\"\n",
	"retract ( )\n", "retract x ( )\n", "//  one\n//\n//     two\n//\n// three\nretract v1.0.0 // four\n", "retract [\"v1\", \"v2\"]\n",
	"godebug default=go1.21\n", "godebug (\n\tpanicnil=1\n\thttp2client=0\n)\n", "godebug a\n", "godebug a=b=c\n", "godebug \"a=b\"\n",
	"godebug a=b c\n", "godebug =\n", "godebug a,b=c\n", "godebug a='b'\n", "godebug\n",
	"tool example.com/t/cmd\n", "tool (\n\ta\n\tb\n)\n", "tool a b\n", "tool \"a\n", "tool 'a'\n", "ignore ./node_modules\n",
	"ignore (\n\t./a\n\tb\n)\n", "ignore\n", "ignore \"a b\"\n",
	"go 1.21\n", "go 1.21.0\n", "go 1.21rc1\n", "go 1\n", "go v1.2\n", "go 1.2 3\n", "go 1.21\ngo 1.22\n", "go (\n\t1.2\n)\n", "go 1.01\n",
	"go 01.2\n", "go 1.2.\n", "go 1.2.03\n", "go 1.2rc\n", "go 1.2.3beta12\n", "go 1.2RC1\n", "go \"1.2\"\n", "go x\ngo 1.2\ngo 1.3\n", "go\n",
	"go 1.0\n", "go 10.20.30\n", "go 1.2\xff\n",
	"toolchain default\n", "toolchain go1\n", "toolchain go2\n", "toolchain go1.21.0-x\n", "toolchain a\ntoolchain default\ntoolchain go1.2\n",
	"toolchain go12\n", "toolchain go1.\n", "toolchain defaults\n", "toolchain\n", "toolchain ( )\n", "toolchain go1 x\n",
	"use ./a\n", "use (\n\t./a\n\t../b // c\n\t\"c d\"\n)\n", "use a b\n", "use\n", "use 'a'\n", "use \"a\n",
	"unknown x\n", "unknown (\n\tx\n)\n", "require x (\n\ty v1.0.0\n)\n", "(\n)\n", "x y ( )\n", "un\xffknown\n", "\"go\" 1.2\n",
	"go 1.21\n\nuse ./a\n\nreplace x.y/z => ../z\n\ngodebug a=b\n", "module m\n\nretract v1.0.0\n\ntool t\n\nignore i\n\nexclude e v1.0.0\n",
	"go x\ntoolchain y\nrequire z\nreplace w\nretract\nuse\ntool\nignore\nmodule\ngodebug\nexclude\n",
	// Each of these tells a deliberate break in the Rust code from the
	// code as it should be.
	"go 0.5\n", "go 0\n", "un\xe4\xb8known x\n", "un\xe4\xb8known (\n)\n", "require x.y/z/v1 bad\n", "retract ( v1.0.0\n",
	"// block\nretract (\n\tv1.0.0 // own\n)\n", "retract (\n\t// a\n\n\t// b\n\tv1.0.0\n)\n", "require x.y/z \"bad\"\n",
	"require x.y/z v1\"\n", "godebug a=b=c\ngodebug =\ngodebug a=\n", "go 1.21\ngo 1.22\ntoolchain go1.21\ntoolchain go1.22\n",
	"replace x.y/z/v1 v1.0.0 => ../a\n", "replace x.y/z/v1 bad => ../a\n", "module m\nmodule n\nmodule o\n",
	"module m\x7f\n", "tool a\xc2\xa0b\n", "module \xc3\xa9\n", "require x.y/z bad+incompatible\n", "require x.y/z v1.2+incompatible\n",
	"require x.y/z v2.0.0+incompatible.1\n",
	// The lax reading: a Go version that only it takes, and what it
	// passes over.
	"go 1.21.0-rc1\n", "go v1.21x\n", "go v1.21\n", "go 1.05x\n", "go 0.5x\n", "go 1.2x 3\n", "go 1.21x\ngo 1.22\n", "go 1.2\xffx\n",
	"go 1.21.\n", "go v1.2.3\n", "go vv1.2x\n", "go 1.x\n", "go \"1.2x\"\n", "go 1.20rc1x\n", "go 10.0-x\n", "go 1.2\x00\n",
	"retract [v1.0.0, bad]\nrequire x.y/z v1.0.0\n", "retract v1.0.0 x y\n", "retract [v1, v2] x\nretract [v1,\n", "retract v1 // why\nretract bad\n",
	"exclude x.y/z\nreplace w\ntool\ngodebug\ntoolchain y\nuse\nunknown\nrequire x.y/z v1.2.3\n", "unknown x (\n\ty\n)\nignore i\n",
	"exclude (\n\tx\n)\nrequire (\n\tx.y/z v1\n)\nmodule (\n\tm\n)\nretract (\n\tbad\n\tv1\n)\n", "go (\n\t1.2\n)\ngo 1.3\n",
	"toolchain x\ntoolchain y\ngo 1.2\n", "require x.y/z\nexclude x.y/z\n", "module m\nmodule n\ngo x\nignore\nrequire x\n",
}

var (
	rulePlain = []string{
		" ", "\n", "\t", "v1.2.3", "v2.0.0", " v1.0.0", "=>", " => ", "[", "]", ",", "(", ")", "require ", "replace ", "retract ",
		"module ", "go ", "toolchain ", "godebug ", "use ", "tool ", "ignore ", "exclude ", "x.y/z", "/v2", ".v1", "+incompatible",
		"-pre", " // indirect", "// Deprecated: x\n", "\n//\n", "=", "../a", " ./b", "1.21", "go1.21", "default", "é", "\"", "\"a\"",
		" (\n", "\n)\n", "0", "1", ".", "/", "v", "gopkg.in/", "-unstable", " // c\n", ";", "\n\n",
	}
	ruleOdd = []string{
		"@", "\\", "'", "`", "\xff", "\xc2\xa0", "\\t", "//", "/*", "\\x41", "\\", "C:", "{", "}", "\r", "\x00", "\xe3\x80\x80", "\"\"",
	}
)

// seedLines is every line of the seeds, once.
func seedLines() []string {
	var lines []string
	seen := map[string]bool{}
	for _, seed := range ruleSeeds {
		for _, line := range strings.Split(seed, "\n") {
			if line != "" && !seen[line] {
				seen[line] = true
				lines = append(lines, line)
			}
		}
	}
	return lines
}

var rulesMode = mode{
	seeds: ruleSeeds, plain: rulePlain, odd: ruleOdd, answer: ruleAnswer, lines: seedLines(),
	sound: func(text string) bool {
		_, modErr := modfile.Parse("go.mod", []byte(text), nil)
		_, workErr := modfile.ParseWork("go.work", []byte(text), nil)
		return modErr == nil || workErr == nil
	},
}

// valid is text as Go's JSON encoder would send it: U+FFFD for each byte
// that is not UTF-8.
func valid(text string) string {
	return string([]rune(text))
}

// failures writes the errors of one half of the answer.
func failures(b *strings.Builder, half string, err error) {
	list := err.(modfile.ErrorList)
	fmt.Fprintf(b, "%s error %d\n", half, len(list))
	for _, e := range list {
		fmt.Fprintf(b, "at %s %q %q\n", position(e.Pos), valid(e.Err.Error()), valid(e.Error()))
	}
}

// shared writes the directives that both kinds of file have.
func shared(b *strings.Builder, version *modfile.Go, toolchain *modfile.Toolchain, godebug []*modfile.Godebug, replace []*modfile.Replace) {
	if version != nil {
		fmt.Fprintf(b, "go %q %s\n", version.Version, position(version.Syntax.Start))
	}
	if toolchain != nil {
		fmt.Fprintf(b, "toolchain %q %s\n", toolchain.Name, position(toolchain.Syntax.Start))
	}
	for _, x := range godebug {
		fmt.Fprintf(b, "godebug %q %q %s\n", x.Key, x.Value, position(x.Syntax.Start))
	}
	for _, x := range replace {
		fmt.Fprintf(b, "replace %q %q %q %q %s\n", x.Old.Path, x.Old.Version, x.New.Path, x.New.Version, position(x.Syntax.Start))
	}
}

// modHalf writes what read, modfile.Parse or modfile.ParseLax, makes of
// text as a go.mod file, as the part of the answer named half.
func modHalf(b *strings.Builder, half, text string, read func(string, []byte, modfile.VersionFixer) (*modfile.File, error)) {
	file, err := read("go.mod", []byte(text), nil)
	if err != nil {
		failures(b, half, err)
		return
	}
	b.WriteString(half + " ok\n")
	if m := file.Module; m != nil {
		fmt.Fprintf(b, "module %q %q %s\n", m.Mod.Path, m.Deprecated, position(m.Syntax.Start))
	}
	shared(b, file.Go, file.Toolchain, file.Godebug, file.Replace)
	for _, x := range file.Require {
		fmt.Fprintf(b, "require %q %q %t %s\n", x.Mod.Path, x.Mod.Version, x.Indirect, position(x.Syntax.Start))
	}
	for _, x := range file.Exclude {
		fmt.Fprintf(b, "exclude %q %q %s\n", x.Mod.Path, x.Mod.Version, position(x.Syntax.Start))
	}
	for _, x := range file.Retract {
		fmt.Fprintf(b, "retract %q %q %q %s\n", x.Low, x.High, x.Rationale, position(x.Syntax.Start))
	}
	for _, x := range file.Tool {
		fmt.Fprintf(b, "tool %q %s\n", x.Path, position(x.Syntax.Start))
	}
	for _, x := range file.Ignore {
		fmt.Fprintf(b, "ignore %q %s\n", x.Path, position(x.Syntax.Start))
	}
	fmt.Fprintf(b, "format %q\n", modfile.Format(file.Syntax))
}

// ruleAnswer is what the package makes of text in each of its three
// readings.
func ruleAnswer(text string) string {
	var b strings.Builder
	modHalf(&b, "mod", text, modfile.Parse)
	if work, err := modfile.ParseWork("go.work", []byte(text), nil); err != nil {
		failures(&b, "work", err)
	} else {
		b.WriteString("work ok\n")
		shared(&b, work.Go, work.Toolchain, work.Godebug, work.Replace)
		for _, x := range work.Use {
			fmt.Fprintf(&b, "use %q %s\n", x.Path, position(x.Syntax.Start))
		}
		fmt.Fprintf(&b, "format %q\n", modfile.Format(work.Syntax))
	}
	modHalf(&b, "lax", text, modfile.ParseLax)
	return b.String()
}
