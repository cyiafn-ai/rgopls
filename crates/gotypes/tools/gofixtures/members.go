package main

import (
	"fmt"
	"go/types"
	"strings"
	_ "unsafe"
)

//go:linkname missingMethod go/types.(*Checker).missingMethod
func missingMethod(check *types.Checker, V, T types.Type, static bool, equivalent func(x, y types.Type) bool, cause *string) (*types.Func, bool)

// candidates returns the names that a program gives to fields,
// functions and types, the first six of them, and two that it does not.
func candidates(program []string) []string {
	var names []string
	seen := map[string]bool{}
	for _, word := range program {
		parts := strings.Split(word, ":")
		switch parts[0] {
		case "field", "func", "tname":
			if name := unescape(parts[2]); !seen[name] && len(names) < 6 {
				seen[name] = true
				names = append(names, name)
			}
		}
	}
	return append(names, "_", "Missing")
}

// askers are the packages that ask for a name.
var askers = []int{1, 2, 0}

// fresh is a program that was run, and what it left, for an observer
// that asks more than one question. After a panic Go's types can be
// half made (an interface keeps the set of every type once Go panicked
// for its type set), which nothing in Rust follows, so the question
// after one that panicked is asked of the program run again.
type fresh struct {
	program []string
	// pair says that the questions are about the two types on top.
	pair  bool
	top   any
	under types.Type
	m     *machine
	stale bool
}

// run runs the program, again or for the first time.
func (f *fresh) run() *fresh {
	f.top, f.m = run(f.program)
	if f.pair {
		f.under = f.m.typ()
	}
	f.stale = false
	return f
}

// ask returns what question answers for the type the program left and
// its machine, and ! where it panics.
func (f *fresh) ask(question func(types.Type, *machine) string) (answer string) {
	if f.stale {
		f.run()
	}
	defer func() {
		if cause := recover(); cause != nil {
			answer = "!"
			f.stale = true
			explain(cause)
		}
	}()
	t, _ := f.top.(types.Type)
	return question(t, f.m)
}

// observeLook runs a program and returns what LookupFieldOrMethod
// finds in its result for each of candidates, as each of askers, of a
// value without and with an address, and the selection that
// LookupSelection makes of it. What is not found is left out.
func observeLook(_ string, program []string) (answer string) {
	defer func() {
		if recover() != nil {
			answer = "panic"
		}
	}()
	asked := (&fresh{program: program}).run()
	if _, ok := asked.top.(types.Type); !ok {
		return skipped
	}
	var parts []string
	for _, name := range candidates(program) {
		for _, asker := range askers {
			for _, addressable := range []bool{false, true} {
				found := asked.ask(func(t types.Type, m *machine) string {
					qf := types.RelativeTo(m.pkgs[1])
					obj, index, indirect := types.LookupFieldOrMethod(t, addressable, m.pkgs[asker], name)
					switch {
					case obj != nil:
						text := fmt.Sprint(index, indirect, " ", types.ObjectString(obj, qf))
						if sel, ok := types.LookupSelection(t, addressable, m.pkgs[asker], name); ok {
							text += " " + types.SelectionString(&sel, qf)
						}
						return text
					case index != nil:
						return fmt.Sprint("A", index)
					case indirect:
						return "P"
					}
					return ""
				})
				if found != "" {
					parts = append(parts, fmt.Sprintf("%s@%d%t=%s", escape(name), asker, addressable, found))
				}
			}
		}
	}
	return strings.Join(parts, ";")
}

// methodSet returns the selections of the method set of a type, and
// where its Lookup finds each of names.
func methodSet(t types.Type, m *machine, names []string) string {
	qf := types.RelativeTo(m.pkgs[1])
	set := types.NewMethodSet(t)
	var parts []string
	for i := range set.Len() {
		sel := set.At(i)
		parts = append(parts, fmt.Sprint(sel.Index(), sel.Indirect(), " ", types.SelectionString(sel, qf)))
	}
	for _, name := range names {
		for _, asker := range askers {
			if sel := set.Lookup(m.pkgs[asker], name); sel != nil {
				parts = append(parts, fmt.Sprintf("%s@%d=%s", escape(name), asker, sel.Obj().Id()))
			}
		}
	}
	return strings.Join(parts, ";")
}

// observeMset runs a program and returns the method set of its result
// and of a pointer to it.
func observeMset(_ string, program []string) (answer string) {
	defer func() {
		if recover() != nil {
			answer = "panic"
		}
	}()
	asked := (&fresh{program: program}).run()
	if _, ok := asked.top.(types.Type); !ok {
		return skipped
	}
	names := candidates(program)
	own := asked.ask(func(t types.Type, m *machine) string { return methodSet(t, m, names) })
	behind := asked.ask(func(t types.Type, m *machine) string { return methodSet(types.NewPointer(t), m, names) })
	return own + " | " + behind
}

// why names the reason of a missing method from the text that the
// checker would report, and the method that was found instead.
func why(cause string) string {
	have := ""
	if _, rest, ok := strings.Cut(cause, "have "); ok {
		// The name ends where the type parameters or the parameters of
		// the method begin.
		have = rest
		if end := strings.IndexAny(rest, "[("); end >= 0 {
			have = rest[:end]
		}
	}
	switch {
	case cause == "":
		return "none"
	case strings.HasPrefix(cause, "(missing method") && have != "":
		return "wrongName " + have
	case strings.HasPrefix(cause, "(missing method"), strings.HasPrefix(cause, "(type "):
		return "notFound"
	case strings.HasPrefix(cause, "(unexported method"):
		return "unexported"
	case strings.HasPrefix(cause, "(wrong type for method"):
		return "wrongSig"
	case strings.HasPrefix(cause, "(ambiguous selector"):
		return "ambigSel"
	case strings.HasSuffix(cause, "has pointer receiver)"):
		return "ptrRecv"
	case strings.HasSuffix(cause, "is a field, not a method)"):
		return "field"
	}
	return "unknown " + cause
}

// observeMissing runs a program and returns the method of the
// interface on top that the type under it is missing, without and with
// static: the id of the method, whether it has the wrong type, and why.
func observeMissing(_ string, program []string) (answer string) {
	defer func() {
		if recover() != nil {
			answer = "panic"
		}
	}()
	asked := (&fresh{program: program, pair: true}).run()
	if _, ok := asked.top.(types.Type); !ok {
		// Go panics for the underlying type of no type, whatever is asked.
		return "panic"
	}
	var parts []string
	for _, static := range []bool{false, true} {
		parts = append(parts, asked.ask(func(t types.Type, _ *machine) string {
			v := asked.under
			iface, isInterface := t.Underlying().(*types.Interface)
			// MissingMethod is this call without the cause. It takes
			// an interface only, where this panics for another type.
			cause := ""
			method, wrong := missingMethod(nil, v, t, static, types.Identical, &cause)
			if isInterface {
				if public, also := types.MissingMethod(v, iface, static); public != method || also != wrong {
					return "differs"
				}
			}
			if method == nil {
				return "nil " + why(cause)
			}
			return fmt.Sprint(method.Id(), " ", wrong, " ", why(cause))
		}))
	}
	// Most types are missing the same method either way.
	if parts[0] == parts[1] {
		parts[1] = "="
	}
	return strings.Join(parts, " | ")
}

var (
	memberNames  = []string{"A", "B", "a", "b", "M", "m", "É"}
	memberLeaves = []string{"basic:2", "basic:17", "iface:0:0", "univ:error", "struct:0", "tname:1:U niltype named"}
)

// memberName returns a name and the package of it: 1 or 2.
func (r *recorder) memberName() (int, string) {
	return 1 + r.members.IntN(2), memberNames[r.members.IntN(len(memberNames))]
}

// method returns a program that makes a method for the defined type on
// top of the stack and adds it: a receiver that is a pointer or not, no
// parameter or one. Go takes a method of the package of its type only.
func (r *recorder) method(pkg int) []string {
	random := r.members
	program := []string{"dup"}
	if random.IntN(2) == 0 {
		program = append(program, "pointer")
	}
	program = append(program, "var:1:r")
	params := random.IntN(4) / 3
	if params == 1 {
		program = append(program, "basic:2", "param:1:x")
	}
	_, name := r.memberName()
	return append(program, fmt.Sprintf("sig:%d:0:0:1:0:0", params), fmt.Sprintf("func:%d:%s", pkg, escape(name)), "addmethod")
}

// iface returns a program that makes an interface of up to three
// methods and sometimes of another interface.
func (r *recorder) iface(depth int) []string {
	random := r.members
	var program []string
	used := map[string]bool{}
	methods := 0
	for range random.IntN(4) {
		pkg, name := r.memberName()
		if used[name] {
			continue
		}
		used[name] = true
		methods++
		params := random.IntN(4) / 3
		if params == 1 {
			program = append(program, "basic:2", "param:1:x")
		}
		program = append(program, fmt.Sprintf("sig:%d:0:0:0:0:0", params), fmt.Sprintf("func:%d:%s", pkg, escape(name)))
	}
	embeddeds := 0
	if depth > 0 && random.IntN(3) == 0 {
		program = append(program, r.iface(depth-1)...)
		embeddeds = 1
	}
	return append(program, fmt.Sprintf("iface:%d:%d", methods, embeddeds))
}

// memberStruct returns a program that makes a struct of the types that
// programs make, each embedded or not, under names that differ.
func (r *recorder) memberStruct(types [][]string) []string {
	random := r.members
	var program []string
	used := map[string]bool{}
	for _, typ := range types {
		pkg, name := r.memberName()
		for used[name] {
			name += "x"
		}
		used[name] = true
		program = append(program, typ...)
		program = append(program, fmt.Sprintf("field:%d:%s:%d", pkg, escape(name), min(1, random.IntN(3))))
	}
	return append(program, fmt.Sprint("struct:", len(types)))
}

// memberType returns a random program that makes a type with fields
// and methods to look up.
func (r *recorder) memberType(depth int) []string {
	random := r.members
	if depth <= 0 {
		return strings.Fields(memberLeaves[random.IntN(len(memberLeaves))])
	}
	depth--
	switch random.IntN(12) {
	case 0, 1, 2:
		var types [][]string
		for range 1 + random.IntN(3) {
			types = append(types, r.memberType(depth))
		}
		return r.memberStruct(types)
	case 3, 4, 5:
		return r.methodful(depth, random.IntN(3))
	case 6:
		return append(r.memberType(depth), "pointer")
	case 7:
		return append(r.memberType(depth), "alias:1:L")
	case 8:
		return r.iface(depth)
	case 9:
		return append(r.iface(depth), "tparam:1:P")
	case 10:
		// A type that two fields embed, each one level down.
		program := append(r.memberType(depth), "dup", "field:1:c:1", "struct:1", "swap")
		program = append(program, "field:1:c:1", "basic:2", "field:1:n:0", "struct:2")
		return append(program, "field:1:b:1", "swap", "field:1:a:1", "struct:2")
	}
	// A defined type that embeds a pointer to itself.
	pkg, name := r.memberName()
	program := []string{fmt.Sprintf("tname:%d:%s", pkg, escape(name)), "niltype", "named", "dup", "pointer", "field:1:self:1"}
	program = append(program, r.memberType(depth)...)
	program = append(program, "field:1:other:1", "struct:2", "setunder")
	if random.IntN(2) == 0 {
		program = append(program, r.method(pkg)...)
	}
	return program
}

// literal returns a random program that makes a type which a defined
// type can have under it: no defined type, alias or type parameter.
func (r *recorder) literal(depth int) []string {
	for {
		program := r.memberType(depth)
		last, _, _ := strings.Cut(program[len(program)-1], ":")
		switch last {
		case "struct", "pointer", "iface", "basic":
			return program
		}
	}
}

// methodful returns a random program that makes a defined type with
// that many methods.
func (r *recorder) methodful(depth, methods int) []string {
	pkg, name := r.memberName()
	program := []string{fmt.Sprintf("tname:%d:%s", pkg, escape(name))}
	program = append(program, r.literal(depth)...)
	program = append(program, "named")
	for range methods {
		program = append(program, r.method(pkg)...)
	}
	return program
}

// writtenMembers are programs written by hand for what the random
// programs rarely make.
var writtenMembers = []string{
	"basic:2 field:1:a:0 struct:1", "basic:2 field:1:a:0 struct:1 pointer", "basic:2 field:1:a:0 struct:1 pointer pointer",
	"iface:0:0 pointer", "univ:error", "univ:error pointer", "univ:error under tname:1:E swap named",
	"tname:1:T basic:2 field:1:a:0 struct:1 pointer named", "niltype field:1:a:0 struct:1", "niltype field:1:a:1 struct:1",
	"niltype field:1:a:1 struct:1 field:1:in:1 struct:1", "niltype tparam:1:P", "univ:error tparam:1:P",
	"univ:error tparam:1:P pointer", "tname:1:T niltype named", "tname:1:T niltype named field:1:T:1 struct:1",
	// Two structs that are made apart and identical, embedded at one depth.
	"basic:2 field:1:x:0 struct:1 field:1:a:1 basic:2 field:1:x:0 struct:1 field:1:b:1 struct:2",
	// An embedded field without a type beside one with a type.
	"basic:2 field:1:x:0 struct:1 field:1:a:1 niltype field:1:b:1 struct:2",
	"niltype field:1:b:1 basic:2 field:1:x:0 struct:1 field:1:a:1 struct:2",
	// A method whose receiver has no type.
	"tname:1:T basic:2 named niltype var:1:r sig:0:0:0:1:0:0 func:1:m addmethod",
	// A defined type without an underlying type that has a method.
	"tname:1:T niltype named dup var:1:r sig:0:0:0:1:0:0 func:1:m addmethod",
	"tname:1:T niltype named dup pointer var:1:r sig:0:0:0:1:0:0 func:1:m addmethod",
}

// writtenMissing are programs of a type and an interface, written by
// hand for each reason that a method is missing.
var writtenMissing = []string{
	// An interface without methods is not asked what the type is.
	"niltype tparam:1:P iface:0:0", "basic:2 iface:0:0",
	// A method of another package, of another case, of another type,
	// with a pointer receiver.
	"tname:1:T basic:2 named dup var:1:r sig:0:0:0:1:0:0 func:1:m addmethod sig:0:0:0:0:0:0 func:2:m iface:1:0",
	"tname:1:T basic:2 named dup var:1:r sig:0:0:0:1:0:0 func:1:m addmethod sig:0:0:0:0:0:0 func:1:m iface:1:0",
	"tname:1:T basic:2 named dup var:1:r sig:0:0:0:1:0:0 func:1:m addmethod sig:0:0:0:0:0:0 func:2:M iface:1:0",
	"tname:1:T basic:2 named dup var:1:r sig:0:0:0:1:0:0 func:1:M addmethod basic:2 param:1:x sig:1:0:0:0:0:0 func:1:M iface:1:0",
	"tname:1:T basic:2 named dup pointer var:1:r sig:0:0:0:1:0:0 func:1:M addmethod sig:0:0:0:0:0:0 func:1:M iface:1:0",
	"tname:1:T basic:2 named dup pointer var:1:r sig:0:0:0:1:0:0 func:1:M addmethod pointer sig:0:0:0:0:0:0 func:1:M iface:1:0",
	// A field of the name, and two of them.
	"basic:2 field:1:M:0 struct:1 sig:0:0:0:0:0:0 func:1:M iface:1:0",
	"basic:2 field:1:M:0 struct:1 dup field:1:a:1 swap alias:1:L field:1:b:1 struct:2 sig:0:0:0:0:0:0 func:1:M iface:1:0",
	// Two interfaces, without and with the method, and with another type of it.
	"iface:0:0 sig:0:0:0:0:0:0 func:1:M iface:1:0", "sig:0:0:0:0:0:0 func:1:M iface:1:0 sig:0:0:0:0:0:0 func:1:M iface:1:0",
	"basic:2 param:1:x sig:1:0:0:0:0:0 func:1:M iface:1:0 sig:0:0:0:0:0:0 func:1:M iface:1:0",
	"sig:0:0:0:0:0:0 func:1:M iface:1:0 tparam:1:P sig:0:0:0:0:0:0 func:1:M iface:1:0",
	// What is no interface where one is asked for.
	"basic:2 basic:2", "basic:2 niltype",
}

// builtMembers are programs too long to write by hand: a field behind
// seven embedded structs, a walk through five defined types that ends in
// two which embed each other, and types with many methods, alone and
// embedded beside a type that has some or all of them.
func builtMembers() [][]string {
	deep := strings.Fields("basic:2 field:1:z:0 basic:2 field:1:a:0 struct:2")
	for at := range 7 {
		deep = append(deep, fmt.Sprintf("field:1:e%d:1", at), "basic:2", fmt.Sprintf("field:1:p%d:0", at))
		if at%2 == 0 {
			// The embedded field is the second of the two.
			deep = append(deep, "swap")
		}
		deep = append(deep, "struct:2")
	}
	cycle := strings.Fields("tname:1:D niltype named dup pointer field:1:d:1 basic:2 field:1:x:0 struct:2 " +
		"tname:1:E swap named pointer field:1:e:1 struct:1 setunder")
	for _, name := range []string{"C", "B", "A"} {
		cycle = append(cycle, "pointer", "field:1:in"+name+":1", "struct:1", "tname:1:"+name, "swap", "named")
	}
	many := func(name string, methods int) []string {
		program := []string{"tname:1:" + name, "basic:2", "named"}
		for at := range methods {
			program = append(program, "dup", "var:1:r", "sig:0:0:0:1:0:0", fmt.Sprintf("func:1:m%02d", at), "addmethod")
		}
		return program
	}
	both := func(first, second int) []string {
		program := append(many("T", first), "field:1:a:1")
		return append(append(program, many("U", second)...), "field:1:b:1", "struct:2")
	}
	// The two fields are ids too: 32 ids are searched one by one and
	// more are found in a table.
	return [][]string{deep, cycle, many("T", 40), both(40, 39), both(29, 29), both(30, 30), both(31, 31)}
}

// fixedMembers records the lookups that every recording has.
func (r *recorder) fixedMembers() {
	for _, program := range writtenMembers {
		r.members3(strings.Fields(program))
	}
	for _, program := range builtMembers() {
		r.members3(program)
	}
	for _, program := range writtenMissing {
		r.record("missing", strings.Fields(program), observeMissing)
	}
}

// members3 records the three observations of a type with members, and
// which methods of an interface a defined type with methods is missing,
// by itself or behind a pointer.
func (r *recorder) members3(program []string) {
	r.record("look", program, observeLook)
	r.record("mset", program, observeMset)
	lacking := append(program, r.iface(1)...)
	r.record("missing", lacking, observeMissing)
	implementer := r.methodful(1, 1+r.members.IntN(3))
	if r.members.IntN(3) == 0 {
		implementer = append(implementer, "pointer")
	}
	having := append(implementer, r.iface(1)...)
	r.record("missing", having, observeMissing)
	r.implementing(lacking)
	r.implementing(having)
}
