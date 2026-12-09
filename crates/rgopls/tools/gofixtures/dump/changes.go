package main

import (
	"bufio"
	"encoding/json"
	"fmt"
	"math/rand"
	"reflect"
	"sort"
	"strconv"
	"strings"

	"golang.org/x/tools/gopls/internal/settings"
)

// A change of settings is four values for Set: what initialize
// carries, the editor's answer for a folder when its view is made, and
// its answers for no folder and for the folder when it says that its
// settings changed. gopls makes the views of a folder anew when the
// options of the folder are no longer what they were, by
// reflect.DeepEqual, which tells a map that is nil from one that is
// empty.

// changedOnce is whether gopls takes the options of a folder for
// changed after the four values of steps: the server's initialize,
// fetchFolderOptions and DidChangeConfiguration.
func changedOnce(steps []any) bool {
	set := func(from *settings.Options, value any) *settings.Options {
		options := from.Clone()
		options.Set(value)
		return options
	}
	session := set(&defaults, steps[0])
	folder := set(session, steps[1])
	session = set(session, steps[2])
	return !reflect.DeepEqual(folder, set(session, steps[3]))
}

// changeAnswer is every answer gopls gives for input, a JSON array of
// four values: "same", "changed", or both with a line "or" between
// them where the order in which Go walks a map decides.
func changeAnswer(input string) string {
	var steps []any
	if err := json.Unmarshal([]byte(input), &steps); err != nil || len(steps) != 4 {
		panic(input)
	}
	seen := map[string]bool{}
	for range tries {
		if changedOnce(steps) {
			seen["changed"] = true
		} else {
			seen["same"] = true
		}
	}
	answers := make([]string, 0, len(seen))
	for answer := range seen {
		answers = append(answers, answer)
	}
	sort.Strings(answers)
	return strings.Join(answers, "\nor\n")
}

// optionSeeds are changes of settings by hand: the four values of
// each.
var optionSeeds = []string{
	// Nothing set, and the same thing set again.
	`[null,null,null,null]`, `[{},{},{},{}]`,
	`[{"gofumpt":true},{"buildFlags":["-x"]},null,{"buildFlags":["-x"]}]`,
	// A change for the folder, and one for the session that the
	// folder takes over or does not.
	`[null,null,null,{"gofumpt":true}]`, `[null,{"gofumpt":true},null,null]`,
	`[null,null,{"gofumpt":true},null]`, `[null,{"gofumpt":false},{"gofumpt":true},{"gofumpt":false}]`,
	`[null,{"gofumpt":true},{"gofumpt":true},null]`, `[{"gofumpt":true},null,{"gofumpt":true},null]`,
	// A value that is the default already.
	`[null,null,null,{"gofumpt":false}]`, `[null,null,null,{"matcher":"Fuzzy"}]`,
	`[null,null,null,{"diagnosticsDelay":"1s"}]`, `[null,null,null,{"diagnosticsDelay":"2s"}]`,
	// A refused value changes nothing.
	`[null,null,null,{"gofumpt":1}]`, `[null,null,{"nosuch":1},{"matcher":"x"}]`,
	// A map with nothing in it is not the map that was never set, for
	// the folder. One the session set is copied, and a copy is nil.
	`[null,null,null,{"analyses":{}}]`, `[null,{"analyses":{}},null,{"analyses":{}}]`,
	`[null,{"analyses":{}},null,null]`, `[{"analyses":{}},null,null,null]`,
	`[null,null,{"analyses":{}},null]`, `[null,null,{"analyses":{}},{"analyses":{}}]`,
	`[null,null,null,{"hints":{}}]`, `[null,null,null,{"semanticTokenTypes":{}}]`,
	`[null,null,null,{"semanticTokenModifiers":{}}]`, `[null,null,null,{"mcpTools":{}}]`,
	`[null,null,null,{"annotations":{}}]`, `[null,{"annotations":{}},null,{"annotations":{"nil":true}}]`,
	`[null,null,null,{"codelenses":{}}]`, `[null,null,null,{"codelenses":{"generate":true}}]`,
	`[null,null,null,{"codelenses":{"generate":false}}]`, `[null,null,null,{"codelenses":{"x":false}}]`,
	`[null,null,null,{"env":{}}]`, `[null,{"env":{}},null,{"env":{}}]`, `[{"env":{}},null,null,null]`,
	`[{"env":{"A":"1"}},null,null,{"env":{}}]`, `[{"env":{"A":"1"}},null,null,{"env":{"A":"1"}}]`,
	`[null,{"env":{"A":"1"}},null,{"env":{"A":1}}]`, `[null,{"env":{"A":"1"}},{"env":{"A":"1"}},null]`,
	`[null,{"env":{"A":"1"}},{"env":{"A":"1"}},{"env":{}}]`, `[null,null,null,{"env":1}]`,
	`[null,null,null,{"env":{"A":null}}]`, `[null,null,null,{"analyses":{"a":1}}]`,
	`[null,{"analyses":{"a":true}},null,{"analyses":{}}]`, `[null,{"hints":{"a":true}},null,{"hints":{"a":true}}]`,
	// A list with nothing in it is the list that was never set.
	`[null,null,null,{"buildFlags":[]}]`, `[null,{"buildFlags":["a"]},null,{"buildFlags":[]}]`,
	`[null,null,null,{"templateExtensions":[]}]`, `[null,null,null,{"templateExtensions":null}]`,
	`[null,null,null,{"directoryFilters":[]}]`, `[null,null,null,{"standaloneTags":[]}]`,
	`[null,null,null,{"standaloneTags":["ignore"]}]`, `[null,null,null,{"workspaceFiles":[]}]`,
	`[null,null,null,{"directoryFilters":["-**/node_modules"]}]`,
	// Settings that keep more than one field, or none.
	`[null,null,null,{"linksInHover":true}]`, `[null,null,null,{"linksInHover":"gopls"}]`,
	`[null,{"linksInHover":false},null,{"linksInHover":"gopls"}]`, `[null,null,null,{"allExperiments":true}]`,
	`[null,null,null,{"noSemanticString":true}]`, `[null,null,null,{"experimentalWorkspaceModule":true}]`,
	`[null,null,null,{"verboseOutput":true}]`, `[null,null,null,{"local":""}]`, `[null,null,null,{"local":"a"}]`,
	`[null,null,null,{"vulncheck":"Imports"}]`, `[null,null,null,{"completionBudget":"100ms"}]`,
	// Values that are no objects.
	`[1,2,3,4]`, `[null,[],null,{}]`, `[null,null,"x",null]`,
}

// emptied are values that leave a list, a map or the environment with
// nothing in it or little, for the settings of gathered.
var (
	gathered = []string{
		"env", "analyses", "hints", "annotations", "codelenses", "semanticTokenTypes", "semanticTokenModifiers", "mcpTools",
		"buildFlags", "directoryFilters", "templateExtensions", "standaloneTags", "workspaceFiles",
	}
	emptied = []string{`{}`, `{}`, `{}`, `[]`, `[]`, `null`, `{"a":true}`, `{"generate":false}`, `["+x"]`, `{"A":"1"}`, `1`}
)

// changeMember is a member of an object of settings built at random,
// one in three a setting that gathers values, with few or none.
func changeMember(rng *rand.Rand, names []string, accepted map[string][]string) string {
	if rng.Intn(3) > 0 {
		return randomMember(rng, names, accepted)
	}
	return strconv.Quote(gathered[rng.Intn(len(gathered))]) + ":" + emptied[rng.Intn(len(emptied))]
}

// object is the members as a JSON object.
func object(members []string) string {
	return "{" + strings.Join(members, ",") + "}"
}

// randomChange is a change of settings built at random. The answers
// for the folder are alike more often than not, and the answer for no
// folder is often nothing or what initialize carried, so that the
// options are the same about half of the time.
func randomChange(rng *rand.Rand, names []string, accepted map[string][]string) string {
	members := func(most int) []string {
		list := make([]string, rng.Intn(most+1))
		for i := range list {
			list[i] = changeMember(rng, names, accepted)
		}
		return list
	}
	first, folder := members(3), members(4)
	steps := []string{object(first), object(folder), "null", object(folder)}
	switch rng.Intn(6) {
	case 0:
		steps[2] = object(first)
	case 1:
		steps[2] = object(members(2))
	case 2:
		steps[2] = "{}"
	}
	after := append([]string(nil), folder...)
	switch roll := rng.Intn(8); {
	case roll == 0 && len(after) > 0:
		at := rng.Intn(len(after))
		after = append(after[:at], after[at+1:]...)
	case roll == 1:
		after = append(after, changeMember(rng, names, accepted))
	case roll == 2 && len(after) > 0:
		after[rng.Intn(len(after))] = changeMember(rng, names, accepted)
	case roll == 3:
		after = members(4)
	case roll == 4:
		rng.Shuffle(len(after), func(i, j int) { after[i], after[j] = after[j], after[i] })
	}
	steps[3] = object(after)
	if rng.Intn(40) == 0 {
		steps[rng.Intn(4)] = settingValues[rng.Intn(len(settingValues))]
	}
	return "[" + strings.Join(steps, ",") + "]"
}

// recordChanges records whether gopls takes the options of a folder
// for changed: for the changes of optionSeeds, then for count built at
// random.
func recordChanges(out *bufio.Writer, src string, count int) {
	emit := func(input, answer string) {
		fmt.Fprintf(out, "%s\t%s\n", strconv.Quote(input), strconv.Quote(answer))
	}
	for _, input := range optionSeeds {
		emit(input, changeAnswer(input))
	}
	if count == 0 {
		return
	}
	names := settingNames(src)
	accepted := surveyed(names, func(string, string) {})
	rng := rand.New(rand.NewSource(2))
	inputs := make([]string, count)
	for i := range inputs {
		inputs[i] = randomChange(rng, names, accepted)
	}
	for i, answer := range answered(inputs, changeAnswer) {
		emit(inputs[i], answer)
	}
}
