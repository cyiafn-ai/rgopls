package main

import (
	"encoding"
	"encoding/json"
	"fmt"
	"reflect"
	"sort"
	"strings"
	"time"
	"unicode"

	"golang.org/x/tools/gopls/internal/protocol"
	"golang.org/x/tools/gopls/internal/protocol/command"
	"golang.org/x/tools/gopls/rgoplslsptypesfixtures/packages"
	"golang.org/x/tools/internal/gocommand"
)

// A union is what the UnmarshalJSON of a union type does: the types it
// tries in order, and the error when none fits.
type union struct {
	message string
	alts    []reflect.Type
}

// A shape is how a type is decoded.
type shape string

const (
	shapeBool    shape = "Bool"
	shapeText    shape = "Text"
	shapeInt32   shape = "Int32"
	shapeUint32  shape = "Uint32"
	shapeFloat64 shape = "Float64"
	shapeAny     shape = "Any"
	shapeRaw     shape = "Raw"
	shapeURI     shape = "Uri"
	shapeTime    shape = "Time"
	shapePointer shape = "Pointer"
	shapeSlice   shape = "Slice"
	shapeMap     shape = "Map"
	shapeStruct  shape = "Struct"
	shapeUnion   shape = "Union"
	shapeChange  shape = "Change"
	shapeReplace shape = "Replace"
)

// A field is one member that encoding/json reads into a struct.
type field struct {
	name  string
	index []int
	typ   reflect.Type
}

// A node is one type of the schema.
type node struct {
	id     int
	typ    reflect.Type
	shape  shape
	elem   reflect.Type // of a pointer, slice or map
	key    reflect.Type // of a map
	fields []field
	union  union
}

// A schema is every type that decoding the roots can reach.
type schema struct {
	nodes []*node
	byTyp map[reflect.Type]*node
	roots map[string]reflect.Type // by the name of the type
}

var (
	textUnmarshaler = reflect.TypeFor[encoding.TextUnmarshaler]()
	jsonUnmarshaler = reflect.TypeFor[json.Unmarshaler]()
	rawMessage      = reflect.TypeFor[json.RawMessage]()
	documentURI     = reflect.TypeFor[protocol.DocumentURI]()
	documentChange  = reflect.TypeFor[protocol.DocumentChange]()
	insertReplace   = reflect.TypeFor[protocol.InsertReplaceEdit]()
	timeTime        = reflect.TypeFor[time.Time]()
)

// The types gopls decodes parameters into, by name: those of the
// methods of its server, and the one of `$/cancelRequest`, which it
// handles before the server.
func serverRoots() map[string]reflect.Type {
	cancel := reflect.TypeFor[protocol.CancelParams]()
	roots := map[string]reflect.Type{cancel.Name(): cancel}
	server := reflect.TypeFor[protocol.Server]()
	for i := range server.NumMethod() {
		method := server.Method(i).Type
		if method.NumIn() < 2 {
			continue
		}
		params := method.In(1)
		if params.Kind() != reflect.Pointer {
			panic(fmt.Sprintf("%s takes %v", server.Method(i).Name, params))
		}
		roots[params.Elem().Name()] = params.Elem()
	}
	return roots
}

// clientRoots adds the types gopls decodes the answers of an editor
// into: the results of the methods of its client, each under "Client."
// and the name of the method. gopls decodes an answer with a plain
// json.Unmarshal, which differs from protocol.UnmarshalJSON only for
// null, and each of these types is nil for null either way.
func clientRoots(roots map[string]reflect.Type) map[string]reflect.Type {
	client := reflect.TypeFor[protocol.Client]()
	for i := range client.NumMethod() {
		method := client.Method(i)
		if method.Type.NumOut() != 2 {
			continue
		}
		result := method.Type.Out(0)
		if kind := result.Kind(); kind != reflect.Pointer && kind != reflect.Slice {
			panic(fmt.Sprintf("%s returns %v", method.Name, result))
		}
		roots["Client."+method.Name] = result
	}
	return roots
}

// commandRoots adds the types gopls decodes the output of the go
// command into, each under "Go." and the name of the command: "Go.Env"
// is the map that takes what `go env -json` prints, "Go.List" one
// package of `go list -json` and "Go.ListM" one module of
// `go list -m -json`, both as go/packages reads them.
func commandRoots(roots map[string]reflect.Type) map[string]reflect.Type {
	roots["Go.Env"] = reflect.TypeFor[map[string]string]()
	roots["Go.List"] = packages.Listed()
	roots["Go.ListM"] = reflect.TypeFor[gocommand.ModuleJSON]()
	return roots
}

// commandArgRoots adds the types gopls decodes the data of a code
// action and the arguments of its commands into: "Data.Command" is the
// protocol.Command that ResolveCodeAction reads out of the data,
// "Args.ApplyFix" the arguments of gopls.apply_fix, "Args.LSP" those of
// gopls.lsp, and "Args.Source" the struct that ExecuteCommand reads the
// last argument of any command into, to find where it was run from.
func commandArgRoots(roots map[string]reflect.Type) map[string]reflect.Type {
	roots["Data.Command"] = reflect.TypeFor[protocol.Command]()
	roots["Args.ApplyFix"] = reflect.TypeFor[command.ApplyFixArgs]()
	roots["Args.LSP"] = reflect.TypeFor[command.LSPArgs]()
	roots["Args.Source"] = reflect.TypeFor[struct {
		Source string `json:"source"`
	}]()
	return roots
}

// streamed says whether go/packages reads the root called name off a
// stream of values, one after the other, with a json.Decoder.
func streamed(name string) bool {
	return name == "Go.Env" || name == "Go.List" || name == "Go.ListM"
}

func newSchema(roots map[string]reflect.Type) *schema {
	s := &schema{byTyp: map[reflect.Type]*node{}, roots: roots}
	names := make([]string, 0, len(roots))
	for name := range roots {
		names = append(names, name)
	}
	sort.Strings(names)
	for _, name := range names {
		s.visit(roots[name])
	}
	return s
}

// visit adds t and what it reaches. A type gets its number before its
// parts do, so a type that contains itself ends.
func (s *schema) visit(t reflect.Type) *node {
	if n := s.byTyp[t]; n != nil {
		return n
	}
	n := &node{id: len(s.nodes), typ: t}
	s.nodes = append(s.nodes, n)
	s.byTyp[t] = n
	if got := rootName(t.String()); got != t.Name() {
		panic(fmt.Sprintf("%v: name %q, derived %q", t, t.Name(), got))
	}
	u, isUnion := unions[t]
	switch {
	case t == rawMessage:
		n.shape = shapeRaw
	case t == documentURI:
		n.shape = shapeURI
	case t == timeTime:
		n.shape = shapeTime
	case t == documentChange:
		n.shape = shapeChange
		n.fields = s.fields(t)
	case t == insertReplace:
		n.shape = shapeReplace
		n.fields = s.fields(t)
	case isUnion:
		n.shape = shapeUnion
		n.union = u
		if f := s.fieldsOf(t); len(f) != 1 || f[0].name != "value" || f[0].typ.Kind() != reflect.Interface {
			panic(fmt.Sprintf("%v is no union", t))
		}
		for _, alt := range u.alts {
			s.visit(alt)
		}
	case reflect.PointerTo(t).Implements(jsonUnmarshaler) || reflect.PointerTo(t).Implements(textUnmarshaler):
		panic(fmt.Sprintf("%v decodes itself and is not known here", t))
	default:
		s.plain(n)
	}
	return n
}

func (s *schema) plain(n *node) {
	t := n.typ
	switch t.Kind() {
	case reflect.Bool:
		n.shape = shapeBool
	case reflect.String:
		n.shape = shapeText
	case reflect.Int32:
		n.shape = shapeInt32
	case reflect.Uint32:
		n.shape = shapeUint32
	case reflect.Float64:
		n.shape = shapeFloat64
	case reflect.Interface:
		if t.NumMethod() != 0 {
			panic(fmt.Sprintf("%v has methods", t))
		}
		n.shape = shapeAny
	case reflect.Pointer:
		n.shape, n.elem = shapePointer, t.Elem()
		if t.Elem().Kind() == reflect.Pointer {
			panic(fmt.Sprintf("%v points to a pointer", t))
		}
		s.visit(t.Elem())
	case reflect.Slice:
		n.shape, n.elem = shapeSlice, t.Elem()
		if t.Elem().Kind() == reflect.Uint8 {
			panic(fmt.Sprintf("%v is bytes", t))
		}
		s.visit(t.Elem())
	case reflect.Map:
		n.shape, n.elem, n.key = shapeMap, t.Elem(), t.Key()
		if t.Key() != documentURI && t.Key() != reflect.TypeFor[string]() {
			panic(fmt.Sprintf("%v has an unknown kind of key", t))
		}
		s.visit(t.Key())
		s.visit(t.Elem())
	case reflect.Struct:
		n.shape = shapeStruct
		n.fields = s.fields(t)
	default:
		panic(fmt.Sprintf("%v: unexpected kind %v", t, t.Kind()))
	}
}

// fields is fieldsOf with the types of the fields visited.
func (s *schema) fields(t reflect.Type) []field {
	fields := s.fieldsOf(t)
	for _, f := range fields {
		s.visit(f.typ)
	}
	return fields
}

// fieldsOf lists the members encoding/json reads into the struct t, in
// the order they are declared, the fields of an embedded struct in the
// place of the struct. Of two fields with one name the less deeply
// embedded one is read, as in encoding/json; what would need more of
// its rules is refused.
func (s *schema) fieldsOf(t reflect.Type) []field {
	var fields []field
	var walk func(t reflect.Type, index []int)
	walk = func(t reflect.Type, index []int) {
		for i := range t.NumField() {
			f := t.Field(i)
			at := append(append([]int{}, index...), i)
			tag, tagged := f.Tag.Lookup("json")
			name, options, _ := strings.Cut(tag, ",")
			if tag == "-" {
				continue
			}
			if options != "" && options != "omitempty" && options != "omitzero" {
				panic(fmt.Sprintf("%v.%s: tag option %q", t, f.Name, options))
			}
			if f.Anonymous && (!tagged || name == "") {
				if f.Type.Kind() != reflect.Struct {
					panic(fmt.Sprintf("%v embeds %v", t, f.Type))
				}
				walk(f.Type, at)
				continue
			}
			if !f.IsExported() {
				continue
			}
			if name == "" {
				name = f.Name
			}
			for _, r := range name {
				if r > unicode.MaxASCII {
					panic(fmt.Sprintf("%v.%s: name %q is not ASCII", t, f.Name, name))
				}
			}
			fields = append(fields, field{name: name, index: at, typ: f.Type})
		}
	}
	walk(t, nil)
	var kept []field
	for i, f := range fields {
		hidden := false
		for j, g := range fields {
			if i == j || !strings.EqualFold(f.name, g.name) {
				continue
			}
			if f.name != g.name || len(f.index) == len(g.index) {
				panic(fmt.Sprintf("%v: names %q and %q clash", t, f.name, g.name))
			}
			hidden = hidden || len(g.index) < len(f.index)
		}
		if !hidden {
			kept = append(kept, f)
		}
	}
	return kept
}

// rootName derives reflect's Type.Name from its Type.String, as the
// decoder in Rust does: an unnamed type has no name.
func rootName(text string) string {
	if strings.ContainsAny(text, "[]*{ ") {
		return ""
	}
	return text[strings.LastIndexByte(text, '.')+1:]
}
