package main

import (
	"fmt"
	"os"
	"path/filepath"
	"sort"
	"strconv"
	"strings"
)

// How many types one file of the table holds, and how many fields: the
// files stay under the 500 lines the gate allows.
const (
	typesPerFile  = 128
	fieldsPerFile = 400
)

const tableHeader = "//! Written by `tools/gofixtures` from gopls v0.24.0. Do not edit it:\n" +
	"//! change the tool and run it again, as `crates/lsptypes/CLAUDE.md` says.\n"

// A fieldKey is a field as the table holds it: fields of two structs
// with one name and one type are one entry.
type fieldKey struct {
	name string
	typ  int
}

// tables writes the schema as Rust into dir, which is src/table of
// crates/lsptypes.
func (s *schema) tables(dir string) {
	keys := map[fieldKey]int{}
	var order []fieldKey
	for _, n := range s.nodes {
		for _, f := range n.fields {
			keys[fieldKey{f.name, s.byTyp[f.typ].id}] = 0
		}
	}
	for key := range keys {
		order = append(order, key)
	}
	sort.Slice(order, func(i, j int) bool {
		if order[i].name != order[j].name {
			return order[i].name < order[j].name
		}
		return order[i].typ < order[j].typ
	})
	for i, key := range order {
		keys[key] = i
	}

	var mod strings.Builder
	mod.WriteString(tableHeader)
	mod.WriteString("//!\n//! The types gopls decodes the parameters of requests into, and what\n")
	mod.WriteString("//! they are made of.\n\n")
	typeFiles := (len(s.nodes) + typesPerFile - 1) / typesPerFile
	fieldFiles := (len(order) + fieldsPerFile - 1) / fieldsPerFile
	for i := range fieldFiles {
		fmt.Fprintf(&mod, "mod fields_%d;\n", i)
	}
	for i := range typeFiles {
		fmt.Fprintf(&mod, "mod types_%d;\n", i)
	}
	mod.WriteString("\nuse crate::schema::{Field, Type};\n\n")
	fmt.Fprintf(&mod, "/// How many types each part of [`TYPES`] but the last holds.\npub const TYPES_PER_PART: usize = %d;\n", typesPerFile)
	fmt.Fprintf(&mod, "/// How many fields each part of [`FIELDS`] but the last holds.\npub const FIELDS_PER_PART: usize = %d;\n\n", fieldsPerFile)
	mod.WriteString("/// Every type, in parts. A type is named by its place.\n")
	fmt.Fprintf(&mod, "pub const TYPES: [&[Type]; %d] = [", typeFiles)
	for i := range typeFiles {
		fmt.Fprintf(&mod, "&types_%d::PART, ", i)
	}
	mod.WriteString("];\n\n/// Every field, in parts: a name with the type it is read into.\n")
	fmt.Fprintf(&mod, "pub const FIELDS: [&[Field]; %d] = [", fieldFiles)
	for i := range fieldFiles {
		fmt.Fprintf(&mod, "&fields_%d::PART, ", i)
	}
	mod.WriteString("];\n\n/// The types that parameters and answers are decoded into, sorted by\n/// the name they are found by, each with its place in [`TYPES`].\n")
	fmt.Fprintf(&mod, "pub const ROOTS: [(&str, u16); %d] = [\n", len(s.roots))
	roots := make([]string, 0, len(s.roots))
	for name := range s.roots {
		roots = append(roots, name)
	}
	sort.Strings(roots)
	for _, name := range roots {
		fmt.Fprintf(&mod, "(%s, %d),\n", strconv.Quote(name), s.byTyp[s.roots[name]].id)
	}
	mod.WriteString("];\n")
	write(dir, "mod.rs", mod.String())

	for i := range fieldFiles {
		part := order[i*fieldsPerFile : min(len(order), (i+1)*fieldsPerFile)]
		var out strings.Builder
		out.WriteString(tableHeader)
		fmt.Fprintf(&out, "\nuse crate::schema::Field;\n\n/// Part %d of the fields.\npub const PART: [Field; %d] = [\n", i, len(part))
		for _, key := range part {
			fmt.Fprintf(&out, "Field::new(%s, %d),\n", strconv.Quote(key.name), key.typ)
		}
		out.WriteString("];\n")
		write(dir, fmt.Sprintf("fields_%d.rs", i), out.String())
	}
	for i := range typeFiles {
		part := s.nodes[i*typesPerFile : min(len(s.nodes), (i+1)*typesPerFile)]
		var out strings.Builder
		out.WriteString(tableHeader)
		fmt.Fprintf(&out, "\nuse crate::schema::{Shape, Type};\n\n/// Part %d of the types.\npub const PART: [Type; %d] = [\n", i, len(part))
		for _, n := range part {
			out.WriteString(s.entry(n, keys))
		}
		out.WriteString("];\n")
		write(dir, fmt.Sprintf("types_%d.rs", i), out.String())
	}
}

// entry writes one type of the table.
func (s *schema) entry(n *node, keys map[fieldKey]int) string {
	name := strconv.Quote(n.typ.String())
	list := func(ids []int) string {
		texts := make([]string, len(ids))
		for i, id := range ids {
			texts[i] = strconv.Itoa(id)
		}
		return "&[" + strings.Join(texts, ", ") + "]"
	}
	fields := func() string {
		ids := make([]int, len(n.fields))
		for i, f := range n.fields {
			ids[i] = keys[fieldKey{f.name, s.byTyp[f.typ].id}]
		}
		return list(ids)
	}
	switch n.shape {
	case shapePointer:
		return fmt.Sprintf("Type::pointer(%s, %d),\n", name, s.byTyp[n.elem].id)
	case shapeSlice:
		return fmt.Sprintf("Type::slice(%s, %d),\n", name, s.byTyp[n.elem].id)
	case shapeMap:
		return fmt.Sprintf("Type::map(%s, %d, %d),\n", name, s.byTyp[n.key].id, s.byTyp[n.elem].id)
	case shapeStruct:
		return fmt.Sprintf("Type::new(%s, Shape::Struct(%s)),\n", name, fields())
	case shapeChange:
		return fmt.Sprintf("Type::new(%s, Shape::Change(%s)),\n", name, fields())
	case shapeReplace:
		return fmt.Sprintf("Type::new(%s, Shape::Replace(%s)),\n", name, fields())
	case shapeUnion:
		ids := make([]int, len(n.union.alts))
		tried := make([]string, len(n.union.alts))
		for i, alt := range n.union.alts {
			ids[i] = s.byTyp[alt].id
			tried[i] = strings.ReplaceAll(alt.String(), "protocol.", "")
		}
		// The decoder in Rust derives the error from the names of
		// the alternatives.
		if derived := "unmarshal failed to match one of [" + strings.Join(tried, " ") + "]"; derived != n.union.message {
			panic(fmt.Sprintf("%v: message %q, derived %q", n.typ, n.union.message, derived))
		}
		return fmt.Sprintf("Type::new(%s, Shape::Union(%s)),\n", name, list(ids))
	default:
		return fmt.Sprintf("Type::new(%s, Shape::%s),\n", name, n.shape)
	}
}

func write(dir, name, text string) {
	if err := os.WriteFile(filepath.Join(dir, name), []byte(text), 0o644); err != nil {
		panic(err)
	}
}
