package main

import "strings"

// form is what the generator knows of a type of a composing file, so
// that it can write a literal of the type that mostly fits.
type form struct {
	// text is the type as written where it is used: a name for a
	// declared type.
	text string
	// kind is 's' for a struct, 'l' for a slice, 'a' for an array, 'm'
	// for a map, 'p' for a pointer, 'r' for the name of a declared
	// type, 'n' for an interface, and for a basic type 'i', 'f', 'c',
	// 't' (a string) or 'b' by the kind of its values.
	kind byte
	// key and elem are the types of the keys and the elements.
	key, elem *form
	// fields are the fields of a struct.
	fields []member
}

// member is a field of a struct of a composing file. An embedded
// field has the name of its type.
type member struct {
	name string
	typ  *form
}

var (
	// composedUses are operands that are composite literals, of types
	// that a package may or may not declare.
	composedUses = []string{"[]int{1}", "[]int{}", "T{}", "U{1}", "&T{}", "[]T{{}}", "[...]int{2: 1}", "[2]int{1, 2, 3}",
		"map[string]int{\"a\": 1}", "map[string]int{\"a\": 1, \"a\": 2}", "struct{ x int }{1}", "struct{ x int }{x: 1}.x",
		"T{x: 1}", "T{x: 1}.x", "V{a, b}", "[]any{1, \"a\", nil}", "[]*T{{}, nil}", "A{1: a}", "B{\"a\": b}", "[]int{a: 1}",
		"[...]string{}", "map[int]T{1: {}}", "int{1}", "any{}", "T{{}}", "&[]int{1, 2}", "[]int{1} == nil", "T{} == T{}",
		"[][]int{{1}, {2, 3}}", "[]int{1: 1, 1: 2}", "map[any]int{1: 1, 1.0: 2, 1: 3}", "struct{}{}", "[1]T{{x: a}}",
		"[]T{0: {}, 0: {}}", "U{T: T{}}", "U{T{}, 1}", "*T{}", "(T{})", "[]int{c: 1}", "map[float64]int{a: 1, a: 2}"}
	// basics are the basic types of the fields, elements and keys of a
	// composing file, by the kind of their values.
	basics = []form{{text: "int", kind: 'i'}, {text: "int", kind: 'i'}, {text: "string", kind: 't'}, {text: "float64", kind: 'f'},
		{text: "bool", kind: 'b'}, {text: "complex128", kind: 'c'}, {text: "any", kind: 'n'}, {text: "uint8", kind: 'i'},
		{text: "float32", kind: 'f'}, {text: "interface{ m() }", kind: 'n'}, {text: "error", kind: 'n'}, {text: "uint64", kind: 'i'}}
	// composedValues are what stands for a value of a basic type, by
	// its kind: constants that are equal now and then, also where
	// they are written differently, and what is no such value.
	composedValues = map[byte][]string{
		'i': {"0", "1", "2", "1", "c", "d", "-1", "1.0", "1.5", "'a'", "\"a\"", "1 << 70", "v", "nil", "true", "c + 1", "2", "int8(1)",
			"1 << 63", "1 << 63", "18446744073709551615", "bad", "bad"},
		'f': {"0.5", "1", "1.0", "big", "big", "+big", "1e100", "c", "2.5", "float64(big)", "-big", "1 << 64", "0.5", "same", "(big)",
			"big + 0", "1 << 63", "1 << 64", "huge", "huge", "-huge", "v", "bad"},
		'c': {"1i", "z", "z", "1", "1 + 0i", "big", "0.5", "1i", "+z", "w", "w", "complex128(z)", "1.0", "0.5 + 0i", "huge"},
		't': {`"a"`, `"b"`, `"a"`, `"ab"`, `"a" + "b"`, "t", "1", "nil", "`a`", `"\x61"`},
		'b': {"true", "false", "true", "1 < 2", "v == 1", "1"},
		'n': {"1", "1", "1.0", "\"a\"", "\"a\"", "nil", "int8(1)", "int8(1)", "c", "d", "big", "big", "z", "true", "'a'", "97", "v",
			"T{}", "[]int{}", "{}", "0.5", "float32(0.5)", "float32(0.5)", "1i", "uint64(1 << 63)", "uint64(1 << 63)", "huge", "huge"},
	}
	// indices are the keys of the elements of an array or slice
	// literal.
	indices = []string{"0", "1", "2", "3", "5", "c", "d", "c + 1", "-1", "1.0", "1.5", "v", "\"a\"", "9223372036854775807",
		"1 << 70", "'a'", "big", "nil", "int8(1)", "0", "1", "bad", "2", "iota", "T", "len", "x"}
	// strayKeys are keys of a struct literal that are not the names of
	// its fields, or are them in other letters.
	strayKeys = []string{"x", "y", "z", "X", "Y", "f", "T", "U", "_", "w", "int", "m", "Z", "V", "Error", "error"}
	// composingTypes are the types that a composing file declares.
	composingTypes = []string{"T", "U", "V", "A", "B"}
	// composingConsts are the constants and variables that the
	// literals of a composing file name.
	composingConsts = []string{"const c = 1", "const d int8 = 2", "const big float64 = 1e100", "const same = big",
		"const huge float64 = 1 << 64", "const z complex128 = 1e100", "const w complex128 = 1e100 + 1i", "const bad int = \"a\"",
		"var v = 1", "var t = \"a\""}
)

// declaredName is the name of a declared type of a composing file.
// Inside a type declaration it is most of the time one of the types
// after it, so that few types are inside themselves.
func (g *generator) declaredName() string {
	if len(g.later) > 0 && !g.chance(8) {
		return pick(g, g.later)
	}
	return pick(g, composingTypes)
}

// formOf is a type of a composing file: a basic type, a declared
// one, or a type made of types.
func (g *generator) formOf(depth int) *form {
	if depth <= 0 || g.chance(3) {
		if g.chance(2) {
			return &form{text: g.declaredName(), kind: 'r'}
		}
		basic := pick(g, basics)
		return &basic
	}
	elem := g.formOf(depth - 1)
	switch g.random.IntN(10) {
	case 0, 1, 2:
		return &form{text: "[]" + elem.text, kind: 'l', elem: elem}
	case 3, 4:
		return &form{text: "[" + pick(g, []string{"2", "3", "1", "0", "c", "4"}) + "]" + elem.text, kind: 'a', elem: elem}
	case 5, 6:
		key := g.formOf(depth - 1)
		return &form{text: "map[" + key.text + "]" + elem.text, kind: 'm', key: key, elem: elem}
	case 7:
		return &form{text: "*" + elem.text, kind: 'p', elem: elem}
	}
	return g.structForm(depth)
}

// structForm is a struct type of a composing file: fields of few
// names, and embedded fields of the declared types.
func (g *generator) structForm(depth int) *form {
	out := &form{kind: 's'}
	var list []string
	for range 1 + g.random.IntN(4) {
		if g.chance(4) {
			name := g.declaredName()
			typ := &form{text: name, kind: 'r'}
			if g.chance(4) {
				typ = &form{text: "*" + name, kind: 'p', elem: typ}
			}
			out.fields = append(out.fields, member{name, typ})
			list = append(list, typ.text)
			continue
		}
		field := member{pick(g, []string{"x", "y", "z", "X", "f", "x", "y"}), g.formOf(depth - 1)}
		out.fields = append(out.fields, field)
		list = append(list, field.name+" "+field.typ.text)
	}
	out.text = "struct{ " + join(list) + " }"
	return out
}

// resolved is the form that a name of a declared type stands for,
// and the form itself for every other type. A name that the file
// does not declare passes for an int.
func (g *generator) resolved(f *form, forms map[string]*form) *form {
	for range 4 {
		if f.kind != 'r' {
			return f
		}
		next := forms[f.text]
		if next == nil {
			break
		}
		if next.kind != 'r' {
			named := *next
			named.text = f.text
			return &named
		}
		f = next
	}
	return &form{text: f.text, kind: 'i'}
}

// keys are the names that a key of a literal of the struct can be:
// its fields, and the fields of the structs that it embeds, two
// levels down.
func (g *generator) keys(f *form, forms map[string]*form, depth int) []member {
	var out []member
	for _, field := range f.fields {
		out = append(out, field)
		typ := g.resolved(field.typ, forms)
		if typ.kind == 'p' {
			typ = g.resolved(typ.elem, forms)
		}
		if strings.TrimPrefix(field.typ.text, "*") == field.name && typ.kind == 's' && depth > 0 {
			out = append(out, g.keys(typ, forms, depth-1)...)
		}
	}
	return out
}

// value is an expression that is a value of the type most of the
// time. With elide a composite literal leaves out its type two times
// in three, as an element of another literal may.
func (g *generator) value(f *form, forms map[string]*form, depth int, elide bool) string {
	typ := g.resolved(f, forms)
	prefix := f.text
	if g.chance(25) {
		prefix = pick(g, []string{"T", "U", "V", "A", "B", "(" + f.text + ")", "*" + f.text, "[...]int", "[]" + f.text, "int", "any"})
	}
	if elide && !g.chance(3) {
		prefix = ""
	}
	if depth <= 0 {
		return pick(g, []string{prefix + "{}", prefix + "{}", "nil", "v", "c", "a", "b", pick(g, composedValues['n'])})
	}
	var parts []string
	switch typ.kind {
	case 'p':
		inner := g.value(typ.elem, forms, depth-1, elide)
		if strings.HasPrefix(inner, "{") || g.chance(4) {
			return inner
		}
		return pick(g, []string{"&", "&", "&", ""}) + inner
	case 's':
		parts = g.structParts(typ, forms, depth)
	case 'l', 'a':
		for range g.random.IntN(5) {
			part := g.value(typ.elem, forms, depth-1, true)
			if g.chance(4) {
				part = pick(g, indices) + ": " + part
			}
			parts = append(parts, part)
		}
		if typ.kind == 'a' && prefix != "" && g.chance(3) {
			prefix = "[...]" + typ.elem.text
		}
	case 'm':
		for range g.random.IntN(5) {
			part := g.value(typ.key, forms, depth-1, true) + ": " + g.value(typ.elem, forms, depth-1, true)
			if g.chance(15) {
				part = g.value(typ.elem, forms, depth-1, true)
			}
			parts = append(parts, part)
		}
	default:
		value := pick(g, composedValues[typ.kind])
		if g.chance(20) {
			value = prefix + "{" + value + "}"
		}
		return value
	}
	return prefix + "{" + strings.Join(parts, ", ") + "}"
}

// structParts are the elements of a literal of the struct: with keys
// half of the time, now and then too many or too few, with a key
// twice or with a key that is no field, and both ways mixed.
func (g *generator) structParts(typ *form, forms map[string]*form, depth int) []string {
	keys := g.keys(typ, forms, 2)
	if len(keys) == 0 {
		keys = []member{{"x", &basics[0]}}
	}
	keyed := g.chance(2)
	count := len(typ.fields)
	if keyed {
		count = g.random.IntN(len(keys) + 2)
	} else if g.chance(5) {
		count = g.random.IntN(count + 3)
	}
	var parts []string
	for at := range count {
		field := keys[at%len(keys)]
		if keyed {
			field = pick(g, keys)
		} else if at < len(typ.fields) {
			field = typ.fields[at]
		}
		part := g.value(field.typ, forms, depth-1, g.chance(8))
		if keyed != g.chance(15) {
			name := field.name
			if g.chance(10) {
				name = pick(g, strayKeys)
			}
			part = name + ": " + part
		}
		parts = append(parts, part)
	}
	return parts
}

// composing is an expression of a composing file: a literal of one
// of its types, and what an expression does with one.
func (g *generator) composing(forms map[string]*form) string {
	typ := g.formOf(2)
	if g.chance(2) {
		typ = &form{text: pick(g, composingTypes), kind: 'r'}
	}
	x := g.value(typ, forms, 1+g.random.IntN(3), false)
	switch g.random.IntN(16) {
	case 0:
		return "&" + x
	case 1:
		return x + "." + pick(g, strayKeys)
	case 2:
		return x + " " + pick(g, []string{"==", "!="}) + " " + pick(g, []string{"nil", x, g.value(typ, forms, 1, false)})
	case 3:
		return pick(g, []string{"T", "U", "any", typ.text, "(" + typ.text + ")", "*", "-", "<-"}) + "(" + x + ")"
	case 4:
		return "(" + x + ")" + pick(g, []string{"", "", ".x", "()", "{}"})
	case 5, 6:
		if g.indexes {
			return g.indexed(x)
		}
	case 7, 8:
		if g.indexes {
			return g.indexed(pick(g, []string{"a", "b", "e", "f", "g", "h", "t", "v", "c"}))
		}
	}
	return x
}

// composingDecls are the declarations of a composing file: the types
// T, U, V, A and B, structs, slices, arrays and maps of each other
// and of basic types, the constants and variables that keys and
// elements name, and variables, constants and types with composite
// literals of those types in them.
func (g *generator) composingDecls() []string {
	forms := map[string]*form{}
	var out []string
	for at, name := range composingTypes {
		if g.chance(8) {
			continue
		}
		g.later = composingTypes[at+1:]
		typ := g.formOf(1 + g.random.IntN(2))
		if name < "V" && !g.chance(4) {
			typ = g.structForm(2)
		}
		forms[name] = typ
		if g.chance(6) {
			name += " ="
		}
		out = append(out, "type "+name+" "+typ.text)
	}
	g.later = nil
	for _, decl := range composingConsts {
		if !g.chance(10) {
			out = append(out, decl)
		}
	}
	for range 2 + g.random.IntN(6) {
		name := pick(g, []string{"a", "b", "e", "f", "g", "a, b", "_", "h"})
		switch g.random.IntN(16) {
		case 0:
			out = append(out, "const "+name+" = "+g.composing(forms))
		case 1:
			out = append(out, "var "+name+" "+pick(g, []string{"T", "U", "V", "A", "B", "any", "*T", "[]T", "int"})+" = "+g.composing(forms))
		case 2:
			out = append(out, "var "+name+" ["+g.composing(forms)+"]int")
		case 3:
			out = append(out, "type "+pick(g, []string{"C", "D", "T"})+" struct{ x ["+g.composing(forms)+"]int; "+pick(g, []string{"T", "U", "y int"})+" }")
		default:
			out = append(out, "var "+name+" = "+g.composing(forms))
		}
	}
	g.random.Shuffle(len(out), func(i, j int) { out[i], out[j] = out[j], out[i] })
	return out
}
