package main

import (
	"math/rand"
	"strings"
)

// What a made-up package is put together from.
var (
	listedIDs = []string{
		"m/a", "m/b", "m/c", "m/cmd", "m/a [m/a.test]", "m/a.test", "m/a_test [m/a.test]", "unsafe",
		"command-line-arguments", "$WS/a", "$WS/x/y", "$WS/gp/src/k", "$WS/a/a.go", "C", "",
	}
	listedDirs  = []string{"$WS/a", "$WS/a", "$WS/b", "$WS", "", "/goroot/src/x", "$WS/a/../b"}
	listedGo    = []string{"a.go", "b.go", "c.go", "$WS/abs.go", "x/../y.go", "a_test.go", ""}
	listedBuilt = []string{"a.go", "b.go", "c.go", "/cache/ab-d", "a.s", "c.cgo1.go", "types.c", "x.GO"}
	listedOther = []string{"a.c", "a.s", "a.h", "$WS/abs.c", "e.txt"}
	listedPos   = []string{"", "", "a/a.go:1:1", "$WS/a/a.go:2", "b.go", "gone.go:1", " a/b.go :3", ":1"}
	listedErr   = []string{
		"x", "import cycle not allowed", "import cycle not allowed in test", " spaced \n",
		notImported, internalUse, "a/a.go:1:1: expected ';'", "no Go files in $WS/a", "$WS/b.go: keyword",
	}
	listedTimes = []string{
		"2024-01-02T03:04:05Z", "2024-01-02T3:04:05Z", "2024-01-02T03:04:05.0Z", "2024-01-02T03:04:05+00:00",
		"2024-01-02T03:04:05,5+01:00", "2024-01-02T03:04:05.500+01:00", "2024-01-02T04:04:05.5+02:00", "soon",
	}
	listedEnvs = []string{
		inModule.out, inModule.out, noModule.out, `{"GOMOD":"","GOPATH":"$WS/gp:$WS"}`, `{"GOMOD":"/dev/null","GOPATH":""}`,
		`null`, ``, `{"GOMOD":1}`, `{"GOPATH":"$WS/gp"} x`,
	}
	listedModules = []string{
		oneModule.out, modulesOfTwo, `{"Path":"m","Main":true,"Dir":"$WS"}{"Path":"n","Main":true,"Dir":"$WS/a"}`,
		`{"Path":"m","Dir":"$WS/x","Replace":{"Path":"/r"}}`, `{"Path":"m","Main":true,"Dir":"."}`, ``, `{"Path":`, `{"Path":"m","Main":1}`,
	}
	listedStderr = []string{
		"go: boom\n", "stat $WS/zz: no such directory $WS/zz\n", "named files must be .go files: x\n",
		"open x: no such file or directory\n", "go build m/empty: no Go files in $WS/empty\n", "# m/a\ncc: error\n",
		"flag provided but not defined: -pgo\n", "# pkg-config --cflags x\n", "outside available modules\n", "",
	}
	listedQueries = [][]string{
		{"./..."}, {"./..."}, {"m/a", "builtin"}, {}, {"file=$WS/a/a.go"}, {"file=$WS/a/a.go"}, {"./...", "file=$WS/a/a.go"},
		{"file=$WS/a/a.go", "file=$WS/b.go"}, {"file=a/a.go"}, {"file=$WS/a/a.txt"}, {"pattern=m/a", "x=y"},
	}
)

// some is a JSON list of some of pool, or null.
func some(rng *rand.Rand, pool []string) string {
	switch rng.Intn(8) {
	case 0:
		return "null"
	case 1:
		return "[]"
	}
	picked := make([]string, 1+rng.Intn(3))
	for i := range picked {
		picked[i] = `"` + pick(rng, pool) + `"`
	}
	return "[" + strings.Join(picked, ",") + "]"
}

// items is how many strings the JSON list text holds.
func items(text string) int {
	if !strings.HasPrefix(text, `["`) {
		return 0
	}
	return strings.Count(text, `","`) + 1
}

// shorter is the JSON list text without its last string.
func shorter(text string) string {
	if cut := strings.LastIndex(text, `","`); cut >= 0 {
		return text[:cut] + `"]`
	}
	return "[]"
}

// sourceFiles is the Go files and the cgo files of a made-up package,
// as two JSON lists. Together they are 0, 1, 2 or 4 files. With 3, 5
// or 6, go/packages has room left behind its list of them, and where
// the files for the compiler are the same list in memory, the files
// that a second listing of the package adds to the two land on each
// other: an accident that rgopls does not have.
func sourceFiles(rng *rand.Rand) (plain, cgo string) {
	plain, cgo = some(rng, listedGo), "[]"
	if rng.Intn(5) == 0 {
		cgo = some(rng, listedGo)
	}
	for total := items(plain) + items(cgo); total == 3 || total > 4; total-- {
		if items(plain) >= items(cgo) {
			plain = shorter(plain)
		} else {
			cgo = shorter(cgo)
		}
	}
	return plain, cgo
}

// listedError is an error as go list prints one.
func listedError(rng *rand.Rand) string {
	text := strings.ReplaceAll(pick(rng, listedErr), "\n", `\n`)
	return `{"ImportStack":` + some(rng, listedIDs[:8]) + `,"Pos":"` + pick(rng, listedPos) + `","Err":"` + text + `"}`
}

// listedModule is a module as go list prints one, which stands in
// for another now and then, at most depth times over.
func listedModule(rng *rand.Rand, depth int) string {
	members := []string{`"Path":"` + pick(rng, []string{"m", "r", ""}) + `"`}
	if rng.Intn(2) == 0 {
		members = append(members, `"Version":"v1.2.3"`, `"Dir":"`+pick(rng, listedDirs)+`"`, `"GoMod":"$WS/go.mod"`, `"GoVersion":"1.27"`)
	}
	if rng.Intn(3) == 0 {
		members = append(members, `"Time":"`+pick(rng, listedTimes)+`"`)
	}
	if rng.Intn(3) == 0 {
		members = append(members, `"Main":true`, `"Error":{"Err":"e"}`)
	}
	if depth > 0 && rng.Intn(3) == 0 {
		members = append(members, `"Replace":`+listedModule(rng, depth-1))
	}
	return "{" + strings.Join(members, ",") + "}"
}

// listedPackage is a package as go list prints one, with members
// picked at random.
func listedPackage(rng *rand.Rand) string {
	id := listedIDs[rng.Intn(8)]
	if rng.Intn(8) == 0 {
		id = pick(rng, listedIDs)
	}
	members := []string{`"ImportPath":"` + id + `"`, `"Dir":"` + pick(rng, listedDirs) + `"`, `"Name":"` + pick(rng, []string{"a", "main", ""}) + `"`}
	maybe := func(one int, member func() string) {
		if rng.Intn(one) == 0 {
			members = append(members, member())
		}
	}
	plain, cgo := sourceFiles(rng)
	members = append(members, `"GoFiles":`+plain)
	maybe(2, func() string { return `"CompiledGoFiles":` + some(rng, listedBuilt) })
	if cgo != "[]" {
		members = append(members, `"CgoFiles":`+cgo)
	}
	maybe(4, func() string { return `"SFiles":` + some(rng, listedOther) + `,"CFiles":` + some(rng, listedOther) })
	maybe(4, func() string {
		return `"IgnoredGoFiles":` + some(rng, listedGo) + `,"IgnoredOtherFiles":` + some(rng, listedOther)
	})
	maybe(4, func() string {
		return `"EmbedFiles":` + some(rng, listedOther) + `,"SysoFiles":` + some(rng, listedOther)
	})
	maybe(2, func() string { return `"Imports":` + some(rng, listedIDs) })
	maybe(4, func() string {
		return `"ImportMap":{"` + pick(rng, listedIDs) + `":"` + pick(rng, listedIDs) + `","x":"` + pick(rng, listedIDs) + `"}`
	})
	maybe(3, func() string { return `"Module":` + listedModule(rng, 2) })
	maybe(5, func() string { return `"ForTest":"m/a"` })
	maybe(2, func() string { return `"DepOnly":` + pick(rng, []string{"true", "false"}) })
	maybe(3, func() string { return `"Error":` + listedError(rng) })
	maybe(5, func() string { return `"DepsErrors":[` + listedError(rng) + `,` + listedError(rng) + `]` })
	return "{" + strings.Join(members, ",") + "}\n"
}

// listedStream is what a go list prints: some packages, one of them
// twice now and then, as it was or a little changed, and seldom
// something that is no package.
func listedStream(rng *rand.Rand) string {
	var packages []string
	for range rng.Intn(6) {
		if len(packages) > 0 && rng.Intn(4) == 0 {
			again := pick(rng, packages)
			switch rng.Intn(4) {
			case 0:
				again = strings.Replace(again, "[]", "null", 1)
			case 1:
				again = strings.Replace(again, "2024-01-02T03:04:05Z", "2024-01-02T3:04:05,00Z", 1)
			}
			packages = append(packages, again)
			continue
		}
		packages = append(packages, listedPackage(rng))
	}
	text := strings.Join(packages, "")
	switch rng.Intn(30) {
	case 0:
		return text + `{"ImportPath":`
	case 1:
		return text + "] " + listedPackage(rng)
	case 2:
		return text + `{"ImportPath":"m/q","GoFiles":{}}`
	case 3:
		if len(text) > 0 {
			return text[:rng.Intn(len(text))]
		}
	}
	return text
}

// listedReply is what a go list does: mostly it prints packages.
func listedReply(rng *rand.Rand) reply {
	switch rng.Intn(10) {
	case 0:
		return reply{err: pick(rng, listedStderr), code: 1}
	case 1:
		return reply{out: listedStream(rng), err: pick(rng, listedStderr), code: 1}
	}
	return reply{out: listedStream(rng)}
}

// randomListing is a load made up at random.
func randomListing(rng *rand.Rand) listing {
	l := listing{
		query: oneOf(rng, listedQueries),
		tags:  goodTags, sizes: goodSizes,
		env:   reply{out: pick(rng, listedEnvs)},
		all:   reply{out: pick(rng, listedModules)},
		main:  reply{out: pick(rng, listedModules)},
		other: listedReply(rng),
	}
	for _, words := range []string{"./...", "$WS/a", "$WS/a/a.go", "$WS"} {
		if rng.Intn(2) == 0 {
			l.asked = append(l.asked, said{words, listedReply(rng)})
		}
	}
	for _, file := range []string{"a/a.go", "a/b.go", "b.go"} {
		if rng.Intn(2) == 0 {
			l.files = append(l.files, file)
		}
	}
	if rng.Intn(6) == 0 {
		l.flags = []string{"-tags=x"}
	}
	if rng.Intn(3) == 0 {
		l.unsaved = []string{pick(rng, []string{"$WS/a/a.go", "$WS/b.go", "$WS/a/a.txt"})}
	}
	switch rng.Intn(25) {
	case 0:
		l.tags = oneOf(rng, []reply{failing, {out: "[go1.1 go1.14]\n"}, {out: "[go1.18]\n"}, {out: "[go1.20]\n"}})
	case 1:
		l.sizes = oneOf(rng, []reply{failing, {out: "amd64 xyz\n"}, {out: "arm64 gc\n"}})
	case 2:
		l.env = failing
	case 3:
		l.all = failing
	case 4:
		l.all, l.main = failing, failing
	}
	return l
}

// oneOf is one of from, picked at random.
func oneOf[T any](rng *rand.Rand, from []T) T { return from[rng.Intn(len(from))] }
