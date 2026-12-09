package main

import (
	"bufio"
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
	"go/ast"
	"go/parser"
	"go/token"
	"math/rand"
	"path/filepath"
	"reflect"
	"regexp"
	"slices"
	"sort"
	"strconv"
	"strings"
	"sync"

	"golang.org/x/tools/gopls/internal/protocol"
	"golang.org/x/tools/gopls/internal/settings"
)

// settingNames are the names gopls's setOne has a case for, read from
// its source under src, so that a setting added upstream is recorded
// without a change here.
func settingNames(src string) []string {
	file, err := parser.ParseFile(token.NewFileSet(), filepath.Join(src, "internal/settings/settings.go"), nil, 0)
	if err != nil {
		panic(err)
	}
	var names []string
	for _, decl := range file.Decls {
		fn, ok := decl.(*ast.FuncDecl)
		if !ok || fn.Name.Name != "setOne" {
			continue
		}
		for _, stmt := range fn.Body.List {
			sw, ok := stmt.(*ast.SwitchStmt)
			if !ok {
				continue
			}
			for _, clause := range sw.Body.List {
				for _, expr := range clause.(*ast.CaseClause).List {
					name, err := strconv.Unquote(expr.(*ast.BasicLit).Value)
					if err != nil {
						panic(err)
					}
					names = append(names, name)
				}
			}
		}
	}
	if len(names) < 81 {
		panic("setOne has fewer cases than gopls v0.24.0 had")
	}
	return names
}

// backslash starts an escape of JSON. It is spelled apart so that no
// tool between the keyboard and this file reads the escape itself.
const backslash = "\\"

// settingValues are JSON values a setting is given. They are meant to
// hold a right and a wrong value for every kind of setting, and what
// each of gopls's readers words differently.
var settingValues = []string{
	`null`, `true`, `false`, `0`, `1`, `-1`, `1.5`, `1e3`, `1e100`, `-2.5e-7`, `123456789012`, `9007199254740993`,
	`9223372036854775807`, `9223372036854775808`, `-9223372036854775808`, `-9223372036854775809`, `1e6`, `100000.5`,
	`""`, `"x"`, `"a b"`, `"q\"q"`, `"tab\there"`, `"é"`, `"pkg.go.dev"`, `"example.com/x"`,
	// The options of the enums, in their own spelling and in others,
	// two of them with the Kelvin sign and the long s, which Go takes
	// for k and s when case does not count.
	`"Fuzzy"`, `"fuzzy"`, `"CASEINSENSITIVE"`, `"CaseSensitive"`, `"FastFuzzy"`, `"fastfuzzy"`, `"Package"`, `"full"`,
	`"Dynamic"`, `"workspace"`, `"ALL"`, `"wor` + "\u212a" + `space"`, `"` + "\u017f" + `ave"`, `"SingleLine"`,
	`"NoDocumentation"`, `"synopsisdocumentation"`, `"FullDocumentation"`, `"Structured"`, `"Both"`, `"link"`,
	`"Definition"`, `"Off"`, `"off"`, `"Imports"`, `"prompt"`, `"Edit"`, `"save"`, `"on"`, `"AUTO"`, `"fsnotify"`,
	`"poll"`, `"gopls"`, `"goimports"`, `"Gopls"`, `"fuzzy "`, `"` + backslash + `u0046uzzy"`,
	// Durations.
	`"1s"`, `"100ms"`, `"1h2m3.5s"`, `"0"`, `"-0"`, `"-1.5h"`, `"+1m"`, `"5"`, `"1d"`, `"abc"`, `".5s"`, `"1."`, `".s"`,
	`"1.s"`, `"1e3s"`, `" 1s"`, `"1s "`, `"1` + "\u00b5" + `s"`, `"9223372036854775807ns"`, `"9223372036854775808ns"`,
	`"-9223372036854775808ns"`, `"99999999999999999999h"`, `"3000000h"`, `"1x` + backslash + `"y"`, `"5` + backslash + `n"`,
	`"1é"`, `"1` + backslash + backslash + `"`, `"1` + backslash + `ud800s"`, `"1.5"`, `"1h2"`, `"-"`, `"+"`,
	// Lists.
	`[]`, `["a"]`, `["a","b"]`, `["a",1]`, `[1,"a"]`, `[null]`, `[["a"]]`, `[true,{}]`, `[".tmpl","gotmpl"]`, `["-tags=x","-v"]`,
	// Directory filters.
	`["+a"]`, `["-b/c/"]`, `["-b/c///"]`, `[""]`, `["+"]`, `["-"]`, `["-/"]`, `["+a/*"]`, `["-**/x"]`, `["+a?/b"]`, `["-a*?"]`,
	`["-a/**b"]`, `["+x","-y//","+**"]`, `["+x","y"]`, `["-**/node_modules","+é"]`, `[" +a"]`,
	// Objects.
	`{}`, `{"a":true}`, `{"a":true,"b":false}`, `{"a":1}`, `{"a":"1"}`, `{"a":null}`, `{"a":[]}`, `{"a":{}}`,
	`{"A":"1","B":"x y"}`, `{"A":"1","B":true}`, `{"A":"","A":"2"}`, `{"a":true,"a":1}`, `{"a":1,"a":true}`,
	`{"a` + backslash + `"b":1}`, `{"é":1}`, `{"":true}`, `{"a":true,"b":true,"c":true,"d":false,"e":true}`,
	// Annotations.
	`{"nil":true,"escape":false}`, `{"Nil":true,"BOUNDS":false,"inline":true}`, `{"noEscape":true}`, `{"noNilcheck":false}`,
	`{"noInline":true}`, `{"noBounds":true}`, `{"NoEscape":true}`, `{"nope":true}`, `{"nil":true,"nil":false}`,
	`{"bounds":true,"noBounds":1}`,
	// Code lenses.
	`{"run_govulncheck":true,"vulncheck":true}`, `{"run_govulncheck":true,"vulncheck":false}`, `{"vulncheck":true}`,
	`{"generate":false,"tidy":false}`, `{"run_govulncheck":true}`, `{"test":true,"vendor":false,"x":true}`,
}

// settingSeeds are sequences of values handed to Options.Set, one
// after the other on the same options: what is not one setting with one
// value.
var settingSeeds = []string{
	`[]`, `[null]`, `[{}]`, `[true]`, `[1]`, `["x"]`, `[[]]`, `[[{"gofumpt":true}]]`, `[null,{}]`,
	`[{"gofumpt":true,"matcher":"fuzzy","nosuch":1}]`,
	`[{"nosuch":1}]`, `[{"":1}]`, `[{".":1}]`, `[{"gofumpt.":true}]`, `[{"Gofumpt":true}]`, `[{"GOFUMPT":true}]`,
	// Only the part after the last dot is the name.
	`[{"ui.completion.matcher":"CaseSensitive"}]`, `[{"x.y.gofumpt":true}]`, `[{".gofumpt":true}]`, `[{"..gofumpt":true}]`,
	`[{"gofumpt.x":true}]`, `[{"ui.semanticTokens":true,"ui.diagnostic.pullDiagnostics":true}]`,
	// One name twice, under two spellings and under one.
	`[{"gofumpt":true,"formatting.gofumpt":true}]`, `[{"a.gofumpt":1,"b.gofumpt":"x"}]`,
	`[{"a.nosuch":1,"b.nosuch":2,"c.nosuch":3}]`, `[{"gofumpt":true,"gofumpt":1}]`, `[{"gofumpt":1,"gofumpt":true}]`,
	`[{"a.matcher":"Fuzzy","b.matcher":"Fuzzy","gofumpt":true}]`,
	// Errors are sorted, whatever they are about.
	`[{"matcher":1,"gofumpt":1,"zeroConfig":1,"nosuch":1,"tempModFile":1,"codelens":{}}]`,
	`[{"noSemanticString":true,"noSemanticNumber":false,"importsSource":"off","fuzzyMatching":true}]`,
	`[{"noSemanticString":1,"importsSource":"x","importsSource":1}]`,
	// What a second value does to what the first left.
	`[{"codelenses":{"generate":false,"x":true}},{"codelenses":{"tidy":false,"x":false}}]`,
	`[{"codelenses":{"vulncheck":true}},{"codelenses":{"run_govulncheck":true}}]`,
	`[{"codelens":{"vulncheck":true,"run_govulncheck":true}}]`, `[{"codelens":{"test":true}},{"codelenses":{"test":false}}]`,
	`[{"env":{"A":"1","B":"2"}},{"env":{"B":"3","C":"4"}}]`, `[{"env":{"A":"1"}},{"env":{}}]`, `[{"env":{"A":"1"}},{"env":1}]`,
	`[{"annotations":{"nil":false}},{"annotations":{"bounds":false}}]`, `[{"annotations":{"nil":false}},{"annotations":{}}]`,
	`[{"analyses":{"a":true}},{"analyses":{"b":false}}]`, `[{"hints":{"a":true}},{"hints":{}}]`,
	`[{"staticcheck":1}]`, `[{"staticcheck":false}]`, `[{"staticcheck":true},{"staticcheck":1}]`,
	`[{"templateExtensions":["a"]},{"templateExtensions":null}]`, `[{"templateExtensions":["a"]},{"templateExtensions":[]}]`,
	`[{"templateExtensions":["a"]},{"templateExtensions":[1]}]`, `[{"directoryFilters":["+a"]},{"directoryFilters":[]}]`,
	`[{"directoryFilters":["+a"]},{"directoryFilters":["b"]}]`, `[{"buildFlags":["a"]},{"buildFlags":["b",1]}]`,
	`[{"buildFlags":["a"]},{"buildFlags":[]}]`, `[{"matcher":"CaseSensitive"},{"matcher":"x"}]`,
	`[{"linksInHover":"gopls"},{"linksInHover":true}]`, `[{"linksInHover":false},{"linksInHover":"Gopls"}]`,
	`[{"linksInHover":[1,"a",null,true,{"k":[]}]}]`, `[{"linksInHover":{"b":1,"a":"x","c":null}}]`,
	`[{"diagnosticsDelay":"2s","completionBudget":"0","reportAnalysisProgressAfter":"1h"},{"diagnosticsDelay":"x"}]`,
	`[{"maxFileCacheBytes":1e3,"memoryLimit":-5},{"memoryLimit":1.5}]`, `[{"local":"a"},{"local":""}]`,
	`[{"pullDiagnostics":true,"semanticTokens":true},{"pullDiagnostics":false}]`, `[{"gofumpt":true},null,1]`,
	`[{"completeUnimported":false,"deepCompletion":false,"expandWorkspaceToModule":false,"zeroConfig":false}]`,
	`[{"allExperiments":true},{"allExperiments":1}]`,
	// What a message quotes, and how: the name and a key as Go's %q
	// does, a duration as the time package does.
	`[{"diagnosticsDelay":"tab\there"}]`, `[{"diagnosticsDelay":"1é"}]`, `[{"completionBudget":"1x\"y"}]`,
	`[{"completionBudget":"1\\"}]`, `[{"completionBudget":"1` + backslash + `ud800s"}]`, `[{"diagnosticsDelay":"1é2\"s"}]`,
	`[{"reportAnalysisProgressAfter":"5\u007f"}]`, `[{"matcher":"tab\there"}]`, `[{"matcher":"é` + backslash + `ud800"}]`,
	`[{"matcher":"q\"q\\"}]`, `[{"hints":{"a\"b":1}}]`, `[{"hints":{"é\t":1}}]`, `[{"a\"b.é\t":1}]`, `[{"gofumpt\n":1}]`,
	`[{"a\"b":1,"x.a\"b":2}]`, `[{"annotations":{"é\t":true}}]`, `[{"directoryFilters":["x\ty"]}]`, `[{"linksInHover":"a\tb"}]`,
	// Where the order in which Go walks a map decides, so that gopls
	// does one thing or another.
	`[{"a.matcher":"CaseSensitive","b.matcher":"CaseInsensitive"}]`, `[{"hints":{"b":"x","a":1}}]`,
	`[{"env":{"A":"1","B":2,"C":"3"}}]`, `[{"env":{"A":1,"B":true}}]`, `[{"annotations":{"Nil":true,"nil":false}}]`,
	`[{"annotations":{"noEscape":true,"nope":true,"x":1}}]`, `[{"buildFlags":[1,null]},{"x.gofumpt":true,"y.gofumpt":false}]`,
	// The names gopls once had for turning an annotation off.
	`[{"annotations":{"noNilcheck":false}}]`, `[{"annotations":{"noInline":true}}]`, `[{"annotations":{"noBounds":true}}]`,
	`[{"annotations":{"NoEscape":true}}]`, `[{"annotations":{"noescape":true}}]`,
	// Lengths of time that are too long, each in another way: one
	// number, a number with its unit, with its fraction, the sum, and
	// the sum for a time that is not negative.
	`[{"diagnosticsDelay":"99999999999999999999h"}]`, `[{"diagnosticsDelay":"3000000h"}]`, `[{"diagnosticsDelay":"2562047.9h"}]`,
	`[{"diagnosticsDelay":"9223372036854775807ns2ns"}]`, `[{"diagnosticsDelay":"9223372036854775808ns"}]`,
	`[{"diagnosticsDelay":"-9223372036854775808ns"}]`, `[{"diagnosticsDelay":"99999999999999999999x"}]`,
	`[{"diagnosticsDelay":"3000000hx"}]`, `[{"diagnosticsDelay":"2562047.9h1"}]`, `[{"diagnosticsDelay":"1h.x"}]`,
	// More settings than a small Go map holds, none of which the order
	// changes.
	`[{"gofumpt":true,"matcher":"Fuzzy","local":"x","usePlaceholders":true,"hoverKind":"SingleLine","vulncheck":"Off",` +
		`"symbolScope":"workspace","symbolStyle":"Full","moveType":true,"moveDeclaration":true,"zeroConfig":false,"staticcheck":true}]`,
}

// defaults are gopls's options before anything is set. Options.Set
// puts a new value in the place of a field and never changes a map or
// a slice that is there, so a copy of the struct is enough.
var defaults = *settings.DefaultOptions()

// leaf is the value of one field as JSON. A slice or a map with
// nothing in it is written the same nil or not: gopls reads both alike.
func leaf(value reflect.Value) string {
	switch value.Kind() {
	case reflect.Slice:
		if value.Len() == 0 {
			return "[]"
		}
	case reflect.Map:
		if value.Len() == 0 {
			return "{}"
		}
	}
	var text bytes.Buffer
	encoder := json.NewEncoder(&text)
	encoder.SetEscapeHTML(false)
	if err := encoder.Encode(value.Interface()); err != nil {
		panic(err)
	}
	return strings.TrimSuffix(text.String(), "\n")
}

// fields are the fields of o that a setting can change, by their Go
// names: the options of the user and the internal ones, and the one
// setting gopls keeps among what the editor announces.
func fields(o *settings.Options) map[string]string {
	found := map[string]string{"ImportsSource": leaf(reflect.ValueOf(o.ImportsSource))}
	var walk func(value reflect.Value)
	walk = func(value reflect.Value) {
		for i := range value.NumField() {
			field, name := value.Field(i), value.Type().Field(i).Name
			if field.Kind() == reflect.Struct {
				walk(field)
				continue
			}
			if _, twice := found[name]; twice {
				panic("two fields are named " + name)
			}
			found[name] = leaf(field)
		}
	}
	walk(reflect.ValueOf(o.UserOptions))
	walk(reflect.ValueOf(o.InternalOptions))
	// gopls has the field and nothing that writes it: the setting is
	// refused as deprecated.
	delete(found, "MemoryMode")
	return found
}

// printDefaults prints every field a setting can change with its value
// before anything is set, a line each.
func printDefaults(out *bufio.Writer) {
	found := fields(&defaults)
	names := make([]string, 0, len(found))
	for name := range found {
		names = append(names, name)
	}
	sort.Strings(names)
	for _, name := range names {
		fmt.Fprintf(out, "%s\t%s\n", name, found[name])
	}
}

// shown is the message gopls shows for what Set returned, as
// handleOptionResult in internal/server/general.go makes it, or a dash
// when it shows none.
func shown(optionErrors []error) string {
	var warnings, errs []string
	for _, err := range optionErrors {
		if errors.Is(err, new(settings.SoftError)) {
			warnings = append(warnings, err.Error())
		} else {
			errs = append(errs, err.Error())
		}
	}
	var msgs []string
	msgType := protocol.Warning
	if len(errs) > 0 {
		msgType = protocol.Error
		sort.Strings(errs)
		msgs = append(msgs, errs...)
	}
	if len(warnings) > 0 {
		sort.Strings(warnings)
		msgs = append(msgs, warnings...)
	}
	if len(msgs) == 0 {
		return "-"
	}
	return fmt.Sprintf("%d %q", uint32(msgType), "Invalid settings: "+strings.Join(msgs, "; "))
}

// outcome is what gopls did with the values of one input: the message
// it shows for each, and the options at the end.
type outcome struct {
	shown   []string
	options settings.Options
}

// setOnce hands each value in steps to Set, on the options the one
// before left.
func setOnce(steps []any) outcome {
	done := outcome{options: defaults}
	for _, step := range steps {
		_, errs := done.options.Set(step)
		done.shown = append(done.shown, shown(errs))
	}
	return done
}

// atFirst are the fields before anything is set.
var atFirst = fields(&defaults)

// text is the outcome as a record holds it: a line for each value with
// the message gopls shows, then a line for each field that is no longer
// what it was at first.
func (o outcome) text() string {
	var changed []string
	for name, value := range fields(&o.options) {
		if atFirst[name] != value {
			changed = append(changed, name+"="+value)
		}
	}
	sort.Strings(changed)
	return strings.Join(append(o.shown, changed...), "\n")
}

// tries is how often one input is handed to gopls. Go walks a map in
// an order it picks anew each time, and for a map of up to eight
// entries one walk in eight is in the order they were put in.
const tries = 160

// setAnswer is every answer gopls gives for input, a JSON array of
// values for Set, with a line "or" between two. There is more than one
// where the order of a map decides: which of two wrong entries is
// reported, or which of two spellings of one name is set last.
func setAnswer(input string) string {
	var steps []any
	if err := json.Unmarshal([]byte(input), &steps); err != nil {
		panic(input + ": " + err.Error())
	}
	var seen []outcome
	for range tries {
		done := setOnce(steps)
		if !slices.ContainsFunc(seen, func(known outcome) bool { return reflect.DeepEqual(known, done) }) {
			seen = append(seen, done)
		}
	}
	answers := make([]string, 0, len(seen))
	for _, done := range seen {
		if answer := done.text(); !slices.Contains(answers, answer) {
			answers = append(answers, answer)
		}
	}
	sort.Strings(answers)
	return strings.Join(answers, "\nor\n")
}

// quotation is a quoted text in a message as a record holds it, where
// the message is quoted once more.
var quotation = regexp.MustCompile(`\\"(\\\\.|[^"\\])*\\"`)

// one is the input that gives the setting name the value.
func one(name, value string) string {
	return "[{" + strconv.Quote(name) + ":" + value + "}]"
}

// firstLine is the first line of the first answer in answer.
func firstLine(answer string) string {
	line, _, _ := strings.Cut(answer, "\n")
	return line
}

// prefixes are put in front of a name: gopls drops them.
var prefixes = []string{"ui.", "build.", "ui.completion.", ".", "x.y.", "formatting."}

// keys and scalars are what an object built at random is made of.
var (
	keys = []string{
		"a", "b", "A", "nil", "Nil", "escape", "inline", "bounds", "noEscape", "noBounds", "run_govulncheck", "vulncheck",
		"generate", "tidy", "test", "GOFLAGS", "CGO_ENABLED", "x y", "é", "",
	}
	scalars = []string{`true`, `true`, `true`, `false`, `false`, `"1"`, `"x"`, `""`, `1`, `null`, `[]`, `{}`}
)

// randomValue is a value for a setting: one of those in from, or an
// object or a list built from parts.
func randomValue(rng *rand.Rand, from []string) string {
	switch roll := rng.Intn(10); {
	case roll < 6:
		return from[rng.Intn(len(from))]
	case roll < 8:
		parts := make([]string, rng.Intn(5))
		for i := range parts {
			parts[i] = strconv.Quote(keys[rng.Intn(len(keys))]) + ":" + scalars[rng.Intn(len(scalars))]
		}
		return "{" + strings.Join(parts, ",") + "}"
	default:
		parts := make([]string, rng.Intn(4))
		for i := range parts {
			parts[i] = []string{`"+a"`, `"-b/c"`, `"x"`, `"-a*"`, `""`, `1`, `null`, `"a b"`}[rng.Intn(8)]
		}
		return "[" + strings.Join(parts, ",") + "]"
	}
}

// randomMember is a member of an object of settings built at random.
// A setting gets a value gopls accepts for it half of the time, and
// any value otherwise.
func randomMember(rng *rand.Rand, names []string, accepted map[string][]string) string {
	name := names[rng.Intn(len(names))]
	from := settingValues
	if good := accepted[name]; len(good) > 0 && rng.Intn(2) == 0 {
		from = good
	}
	switch rng.Intn(12) {
	case 0:
		name = prefixes[rng.Intn(len(prefixes))] + name
	case 1:
		name = strings.ToUpper(name[:1]) + name[1:]
	case 2:
		name = []string{"nosuch", "", "gofumpt.", "Matcher"}[rng.Intn(4)]
	}
	return strconv.Quote(name) + ":" + randomValue(rng, from)
}

// randomSteps is an input built at random: up to three values for Set,
// most of them objects of up to six settings. An object has at most
// eight members, see tries.
func randomSteps(rng *rand.Rand, names []string, accepted map[string][]string) string {
	steps := make([]string, 1+rng.Intn(5)/2)
	for i := range steps {
		if rng.Intn(30) == 0 {
			steps[i] = settingValues[rng.Intn(len(settingValues))]
			continue
		}
		members := make([]string, rng.Intn(7))
		for j := range members {
			members[j] = randomMember(rng, names, accepted)
		}
		steps[i] = "{" + strings.Join(members, ",") + "}"
	}
	return "[" + strings.Join(steps, ",") + "]"
}

// recordSettings records what gopls's Options.Set does: with every
// setting given every value of settingValues, alone, then with the
// sequences of settingSeeds, then with count inputs built at random.
//
// Of the values that give one and the same answer for a setting, only
// the first is recorded: fifty values that are no bool say nothing more
// about a bool than one does. Refusals that differ in what they quote
// count as the same. What is quoted how is in settingSeeds.
func recordSettings(out *bufio.Writer, src string, count int) {
	names := settingNames(src)
	emit := func(input, answer string) {
		fmt.Fprintf(out, "%s\t%s\n", strconv.Quote(input), strconv.Quote(answer))
	}
	accepted := surveyed(names, emit)
	for _, input := range settingSeeds {
		emit(input, setAnswer(input))
	}
	rng := rand.New(rand.NewSource(1))
	inputs := make([]string, count)
	for i := range inputs {
		inputs[i] = randomSteps(rng, names, accepted)
	}
	for i, answer := range answered(inputs, setAnswer) {
		emit(inputs[i], answer)
	}
}

// surveyed gives every setting of names every value of settingValues,
// alone, hands emit the inputs that say something new, and returns the
// values gopls accepts for each setting.
func surveyed(names []string, emit func(input, answer string)) map[string][]string {
	accepted := map[string][]string{}
	for _, name := range names {
		told := map[string]bool{}
		for _, value := range settingValues {
			input := one(name, value)
			answer := setAnswer(input)
			key := answer
			if firstLine(answer) == "-" {
				accepted[name] = append(accepted[name], value)
			} else {
				key = quotation.ReplaceAllString(firstLine(answer), "")
			}
			if !told[key] {
				told[key] = true
				emit(input, answer)
			}
		}
	}
	return accepted
}

// answered is the answer of answer for each input, worked out by
// eight at a time.
func answered(inputs []string, answer func(string) string) []string {
	answers := make([]string, len(inputs))
	var workers sync.WaitGroup
	for worker := range 8 {
		workers.Go(func() {
			for i := worker; i < len(inputs); i += 8 {
				answers[i] = answer(inputs[i])
			}
		})
	}
	workers.Wait()
	return answers
}
