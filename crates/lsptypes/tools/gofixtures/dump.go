package main

import (
	"bytes"
	"encoding/json"
	"fmt"
	"reflect"
	"sort"
	"strconv"
	"strings"

	"golang.org/x/tools/gopls/internal/protocol"
)

// answer decodes params as gopls decodes the parameters of a request
// into the type called root, and returns what the test in Rust must
// find: "E " and the error, "P " and the panic, or "V " and the value.
func (s *schema) answer(root string, params []byte) (text string) {
	t, ok := s.roots[root]
	if !ok {
		panic("no root " + root)
	}
	v := reflect.New(t)
	defer func() {
		if r := recover(); r != nil {
			text = fmt.Sprint("P ", r)
		}
	}()
	if err := protocol.UnmarshalJSON(json.RawMessage(params), v.Interface()); err != nil {
		return "E " + err.Error()
	}
	var out strings.Builder
	out.WriteString("V ")
	s.dump(&out, v.Elem())
	return out.String()
}

// answerStream decodes text as go/packages decodes what the go command
// prints: one value of the type called root after the other, with a
// json.Decoder, for as long as its More says there is one. It returns
// a line for each value, "V " and the value, and "E " and the error
// as the last line when a value did not decode.
func (s *schema) answerStream(root string, text []byte) string {
	t, ok := s.roots[root]
	if !ok {
		panic("no root " + root)
	}
	var lines []string
	for dec := json.NewDecoder(bytes.NewReader(text)); dec.More(); {
		v := reflect.New(t)
		if err := dec.Decode(v.Interface()); err != nil {
			lines = append(lines, "E "+err.Error())
			break
		}
		var out strings.Builder
		out.WriteString("V ")
		s.dump(&out, v.Elem())
		lines = append(lines, out.String())
	}
	return strings.Join(lines, "\n")
}

// answerFirst decodes text as go/packages decodes what `go env -json`
// prints: the first value alone, with the Decode of a json.Decoder,
// which does not ask More first.
func (s *schema) answerFirst(root string, text []byte) string {
	t, ok := s.roots[root]
	if !ok {
		panic("no root " + root)
	}
	v := reflect.New(t)
	if err := json.NewDecoder(bytes.NewReader(text)).Decode(v.Interface()); err != nil {
		return "E " + err.Error()
	}
	var out strings.Builder
	out.WriteString("V ")
	s.dump(&out, v.Elem())
	return out.String()
}

// dump writes v so that two values are written the same exactly when
// no Go code can tell them apart: a nil slice is not an empty one, and
// a field of a struct is left out when it is the zero value. A time is
// the exception: the decoder in Rust keeps the text of one and not the
// instant, so every time is written alike.
func (s *schema) dump(out *strings.Builder, v reflect.Value) {
	n := s.byTyp[v.Type()]
	if n == nil {
		panic(fmt.Sprintf("%v is not in the schema", v.Type()))
	}
	switch n.shape {
	case shapeBool:
		out.WriteString(strconv.FormatBool(v.Bool()))
	case shapeText, shapeURI:
		out.WriteString(strconv.Quote(v.String()))
	case shapeTime:
		out.WriteString("time")
	case shapeInt32:
		out.WriteString(strconv.FormatInt(v.Int(), 10))
	case shapeUint32:
		out.WriteString(strconv.FormatUint(v.Uint(), 10))
	case shapeFloat64:
		out.Write(canonical(v.Float()))
	case shapeAny:
		if v.IsNil() {
			out.WriteString("nil")
			return
		}
		out.WriteString("any(")
		out.Write(canonical(v.Interface()))
		out.WriteString(")")
	case shapeRaw:
		if v.IsNil() {
			out.WriteString("nil")
			return
		}
		out.WriteString("raw(")
		out.Write(v.Bytes())
		out.WriteString(")")
	case shapePointer:
		if v.IsNil() {
			out.WriteString("nil")
			return
		}
		out.WriteString("&")
		s.dump(out, v.Elem())
	case shapeSlice:
		if v.IsNil() {
			out.WriteString("nil")
			return
		}
		out.WriteString("[")
		for i := range v.Len() {
			if i > 0 {
				out.WriteString(",")
			}
			s.dump(out, v.Index(i))
		}
		out.WriteString("]")
	case shapeMap:
		s.dumpMap(out, v)
	case shapeStruct, shapeChange, shapeReplace:
		out.WriteString("{")
		first := true
		for _, f := range n.fields {
			fv := v.FieldByIndex(f.index)
			if fv.IsZero() {
				continue
			}
			if !first {
				out.WriteString(",")
			}
			first = false
			out.WriteString(f.name)
			out.WriteString(":")
			s.dump(out, fv)
		}
		out.WriteString("}")
	case shapeUnion:
		s.dumpUnion(out, n, v)
	default:
		panic("unexpected shape " + n.shape)
	}
}

func (s *schema) dumpMap(out *strings.Builder, v reflect.Value) {
	if v.IsNil() {
		out.WriteString("nil")
		return
	}
	keys := v.MapKeys()
	sort.Slice(keys, func(i, j int) bool { return keys[i].String() < keys[j].String() })
	out.WriteString("map[")
	for i, key := range keys {
		if i > 0 {
			out.WriteString(",")
		}
		out.WriteString(strconv.Quote(key.String()))
		out.WriteString(":")
		s.dump(out, v.MapIndex(key))
	}
	out.WriteString("]")
}

// dumpUnion writes which alternative the union holds, by its place in
// the order UnmarshalJSON tries them, and the value.
func (s *schema) dumpUnion(out *strings.Builder, n *node, v reflect.Value) {
	held := v.Field(0)
	if held.IsNil() {
		out.WriteString("nil")
		return
	}
	held = held.Elem()
	for i, alt := range n.union.alts {
		if alt == held.Type() {
			fmt.Fprintf(out, "%d(", i)
			s.dump(out, held)
			out.WriteString(")")
			return
		}
	}
	panic(fmt.Sprintf("%v holds a %v", n.typ, held.Type()))
}

// canonical writes a decoded value as JSON, the keys of every object
// in order.
func canonical(v any) []byte {
	out, err := json.Marshal(v)
	if err != nil {
		panic(err)
	}
	return out
}
