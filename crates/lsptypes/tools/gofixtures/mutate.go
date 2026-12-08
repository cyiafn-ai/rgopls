package main

import (
	"fmt"
	"math/rand/v2"
	"reflect"
	"strconv"
	"strings"
)

// A value is JSON as it will be written: members in order, names that
// may repeat, and scalars as their text. typ is the Go type the value
// was made for, when it was made for one.
type value struct {
	kind    byte // 's' scalar, '{' or '['
	text    string
	members []member
	elems   []*value
	typ     reflect.Type
}

type member struct {
	name  string
	value *value
}

func scalar(text string) *value { return &value{kind: 's', text: text} }

// write appends v, with a space after each colon and comma when wide.
func (v *value) write(out *strings.Builder, wide bool) {
	sep := func(s string) {
		out.WriteString(s)
		if wide {
			out.WriteString(" ")
		}
	}
	switch v.kind {
	case 's':
		out.WriteString(v.text)
	case '[':
		out.WriteString("[")
		for i, e := range v.elems {
			if i > 0 {
				sep(",")
			}
			e.write(out, wide)
		}
		out.WriteString("]")
	case '{':
		out.WriteString("{")
		for i, m := range v.members {
			if i > 0 {
				sep(",")
			}
			out.WriteString(strconv.Quote(m.name))
			sep(":")
			m.value.write(out, wide)
		}
		out.WriteString("}")
	}
}

// all lists v and every value in it.
func (v *value) all(into *[]*value) {
	*into = append(*into, v)
	for _, m := range v.members {
		m.value.all(into)
	}
	for _, e := range v.elems {
		e.all(into)
	}
}

var (
	texts = []string{`""`, `"a"`, `"b c"`, `"h\u00e9llo"`, `"x\ny"`, `"\ud800"`, `"create"`, `"markdown"`, `"<&>"`}
	uris  = []string{`"file:///a/b.go"`, `"file:///c:/x"`, `""`, `"file://host/p"`, `"file:///a%20b"`,
		`"file:///%E4%BD%A0"`, `"file:///a b"`, `"file:///a%2Fb?q#f"`, `"file:///c%3A/%ff"`}
	ints   = []string{"0", "1", "-1", "42", "2147483647", "-2147483648", "-0"}
	uints  = []string{"0", "1", "7", "4294967295"}
	floats = []string{"0", "1.5", "-0", "1e2", "3", "-2.5E-3", "1e-999"}
	// odd holds what stands where it should not.
	odd = []string{"null", "true", "false", "0", "1", "-1", "1.5", "1e2", "-0", "99999999999", "4294967296",
		"2147483648", "-2147483649", "1e999", "-1e999", "1.0", "1E0", `"x"`, `""`, `"file:///m"`, `"http://x"`,
		`"file:///a%zz"`, `"file:///a%2"`, `"FILE:///a"`, `"file:/a"`, `"create"`, `"rename"`, `"delete"`, "[]", "[1]", "[null]", `["a"]`, "[[]]", "{}",
		`{"x":1}`, `{"kind":"create"}`, `{"kind":"delete","uri":"file:///d"}`, `{"textDocument":null}`,
		`{"a":[1e999]}`, `{"0":1e999}`, `{"":1e999}`, `{"a/b~c":{"d.5":1e999}}`, `{"newText":"n","insert":{}}`,
		`{"newText":"n","replace":{}}`, `{"newText":"n","insert":{},"replace":{}}`, `{"value":"v","kind":"k"}`,
		`{"kind":[1,"a",null,true,{"b":1.5,"a":1e21,"c":1e-7,"d":123456789}]}`, `{"kind":{"z":null,"a":"q\"\n"}}`}
	// names holds member names no struct has.
	names = []string{"", "0", "zz", "a/b~c", "d.5", "12", "Value", "\u212a"}
)

func pick(rng *rand.Rand, from []string) string { return from[rng.IntN(len(from))] }

// free makes a value for a place that takes any JSON.
func free(rng *rand.Rand, depth int) *value {
	switch n := rng.IntN(8); {
	case n < 4 || depth > 2:
		return scalar(pick(rng, []string{"null", "true", "1", "-2.5", "1e2", "12345678901234567890", `"s"`, `"<x>"`}))
	case n < 6:
		v := &value{kind: '['}
		for range rng.IntN(3) {
			v.elems = append(v.elems, free(rng, depth+1))
		}
		return v
	default:
		v := &value{kind: '{'}
		for range rng.IntN(3) {
			v.members = append(v.members, member{pick(rng, []string{"a", "b", "a", "z y", ""}), free(rng, depth+1)})
		}
		return v
	}
}

// sample makes a value that decodes into t without an error, mostly.
func (s *schema) sample(rng *rand.Rand, t reflect.Type, depth int) *value {
	v := s.sampled(rng, t, depth)
	v.typ = t
	return v
}

func (s *schema) sampled(rng *rand.Rand, t reflect.Type, depth int) *value {
	n := s.byTyp[t]
	switch n.shape {
	case shapeBool:
		return scalar(pick(rng, []string{"true", "false"}))
	case shapeText:
		return scalar(pick(rng, texts))
	case shapeURI:
		return scalar(pick(rng, uris))
	case shapeInt32:
		return scalar(pick(rng, ints))
	case shapeUint32:
		return scalar(pick(rng, uints))
	case shapeFloat64:
		return scalar(pick(rng, floats))
	case shapeAny, shapeRaw:
		return free(rng, 0)
	case shapePointer:
		return s.sample(rng, n.elem, depth)
	case shapeSlice:
		v := &value{kind: '['}
		for range rng.IntN(4) {
			v.elems = append(v.elems, s.sample(rng, n.elem, depth+1))
		}
		return v
	case shapeMap:
		v := &value{kind: '{'}
		keys := []string{"a", "b", "a"}
		if n.key == documentURI {
			keys = []string{"file:///a", "file:///b", "file://a", ""}
		}
		for range rng.IntN(3) {
			v.members = append(v.members, member{pick(rng, keys), s.sample(rng, n.elem, depth+1)})
		}
		return v
	case shapeStruct:
		return s.sampleStruct(rng, n, depth)
	case shapeUnion:
		return s.sample(rng, n.union.alts[rng.IntN(len(n.union.alts))], depth)
	case shapeChange:
		f := n.fields[rng.IntN(len(n.fields))]
		v := s.sample(rng, f.typ.Elem(), depth)
		if kind := strings.ToLower(strings.TrimSuffix(f.name, "File")); f.name != "TextDocumentEdit" {
			v.members = append([]member{{"kind", scalar(strconv.Quote(kind))}}, v.members...)
		} else if rng.IntN(4) > 0 {
			v.members = append(v.members, member{"textDocument", s.sample(rng, s.fieldsOf(f.typ.Elem())[0].typ, depth+1)})
		}
		return v
	case shapeReplace:
		v := &value{kind: '{'}
		for _, f := range n.fields {
			if rng.IntN(5) > 0 {
				v.members = append(v.members, member{f.name, s.sample(rng, f.typ, depth+1)})
			}
		}
		return v
	}
	panic("unexpected shape " + n.shape)
}

func (s *schema) sampleStruct(rng *rand.Rand, n *node, depth int) *value {
	v := &value{kind: '{'}
	for _, f := range n.fields {
		// Deep down only scalars are written, so that a type that
		// holds itself ends.
		k := f.typ.Kind()
		nested := k == reflect.Pointer || k == reflect.Slice || k == reflect.Map || k == reflect.Struct
		if depth > 5 && nested || rng.IntN(10) < 3+depth {
			continue
		}
		v.members = append(v.members, member{f.name, s.sample(rng, f.typ, depth+1)})
	}
	rng.Shuffle(len(v.members), func(i, j int) { v.members[i], v.members[j] = v.members[j], v.members[i] })
	return v
}

// respell writes a member name another way, which Go may or may not
// take for the same name.
func respell(rng *rand.Rand, name string) string {
	switch rng.IntN(7) {
	case 0:
		return strings.ToUpper(name)
	case 1:
		return strings.ToLower(name)
	case 2:
		return strings.Title(name)
	case 3:
		return strings.NewReplacer("s", "\u017f", "k", "\u212a", "K", "\u212a").Replace(name)
	case 4:
		return name + "_"
	case 5:
		return strings.Replace(name, "e", "\u00e9", 1)
	default:
		return pick(rng, names)
	}
}

// mutate changes one thing somewhere in root.
func (s *schema) mutate(rng *rand.Rand, root *value) {
	var all []*value
	root.all(&all)
	v := all[rng.IntN(len(all))]
	if v == root && len(all) > 1 && rng.IntN(6) > 0 {
		v = all[1+rng.IntN(len(all)-1)]
	}
	filled := v.kind == '{' && len(v.members) > 0
	switch n := rng.IntN(20); {
	case n < 4 && filled:
		// A member again, under its name or one like it.
		m := v.members[rng.IntN(len(v.members))]
		again := scalar(pick(rng, odd))
		if m.value.typ != nil && rng.IntN(4) > 0 {
			again = s.sample(rng, m.value.typ, 3)
		}
		name := m.name
		if rng.IntN(3) == 0 {
			name = respell(rng, name)
		}
		v.members = append(v.members, member{name, again})
	case n < 7 && filled:
		i := rng.IntN(len(v.members))
		v.members[i].name = respell(rng, v.members[i].name)
	case n < 9 && v.kind == '{':
		v.members = append(v.members, member{pick(rng, names), scalar(pick(rng, odd))})
	case n < 10 && filled:
		i := rng.IntN(len(v.members))
		v.members = append(v.members[:i], v.members[i+1:]...)
	case n < 12 && v.kind == '[':
		v.elems = append(v.elems, scalar(pick(rng, odd)))
	case n == 12:
		inner := *v
		*v = value{kind: '[', elems: []*value{&inner}}
	default:
		*v = *scalar(pick(rng, odd))
	}
}

// records writes count inputs for each root with Go's answers.
func (s *schema) records(out *strings.Builder, count int, seed uint64) {
	rng := rand.New(rand.NewPCG(seed, 0x6c7370))
	names := make([]string, 0, len(s.roots))
	for name := range s.roots {
		names = append(names, name)
	}
	sortStrings(names)
	for _, name := range names {
		for i := range count {
			root := s.sample(rng, s.roots[name], 0)
			for range i % 4 {
				s.mutate(rng, root)
			}
			var text strings.Builder
			root.write(&text, i%7 == 6)
			s.record(out, name, text.String())
		}
	}
}

// record writes one input and Go's answer for it.
func (s *schema) record(out *strings.Builder, root, params string) {
	fmt.Fprintf(out, "%s\t%s\n", strconv.Quote(root+" "+params), strconv.Quote(s.answer(root, []byte(params))))
}
