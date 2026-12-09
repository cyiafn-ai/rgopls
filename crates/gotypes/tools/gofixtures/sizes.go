package main

import (
	"fmt"
	"go/types"
	"math"
	"strings"
)

// layouts are the sizes that a size record asks: the gc compiler and
// Go's standard sizes, with words of 4 and 8 bytes and largest
// alignments of 2, 4 and 8.
var layouts = [][2]string{{"gc", "amd64"}, {"gc", "386"}, {"gccgo", "arm"}, {"gccgo", "m68k"}, {"gccgo", "amd64"}}

// try returns what ask answers, and ! where it panics.
func try(ask func() string) (answer string) {
	defer func() {
		if cause := recover(); cause != nil {
			answer = "!"
			explain(cause)
		}
	}()
	return ask()
}

// observeSize runs a program and returns the alignment and the size of
// its result for each of layouts, and of a struct the offsets of its
// fields.
func observeSize(_ string, program []string) (answer string) {
	defer func() {
		if recover() != nil {
			answer = "panic"
		}
	}()
	top, _ := run(program)
	t, ok := top.(types.Type)
	if !ok {
		return skipped
	}
	var fields []*types.Var
	probe := func() string {
		fields = nil
		s, ok := t.Underlying().(*types.Struct)
		if !ok {
			return ""
		}
		for i := range s.NumFields() {
			fields = append(fields, s.Field(i))
		}
		return "struct"
	}
	kind := try(probe)
	// After a panic Go's types are not what they were: an interface
	// keeps the type set of every type, and an instance is expanded
	// again. So every question after one is asked of the program run
	// anew, as the first that is asked of it.
	ask := func(question func() string) string {
		answer := try(question)
		if answer == "!" {
			top, _ := run(program)
			t = top.(types.Type)
			if kind == "struct" {
				probe()
			}
		}
		return answer
	}
	if kind == "!" {
		ask(func() string { return "!" })
	}
	var parts []string
	for _, layout := range layouts {
		sizes := types.SizesFor(layout[0], layout[1])
		part := ask(func() string { return fmt.Sprint(sizes.Alignof(t)) }) + "/" +
			ask(func() string { return fmt.Sprint(sizes.Sizeof(t)) })
		if kind == "struct" {
			part += "/" + ask(func() string {
				var offsets []string
				for _, offset := range sizes.Offsetsof(fields) {
					offsets = append(offsets, fmt.Sprint(offset))
				}
				return strings.Join(offsets, ",")
			})
		}
		parts = append(parts, part)
	}
	return strings.Join(parts, " ")
}

// observeSizesFor returns what SizesFor knows of a compiler and an
// architecture: the size of a word, the largest alignment up to 8, and
// the size of a struct that the gc compiler rounds up.
func observeSizesFor(_ string, program []string) string {
	sizes := types.SizesFor(program[0], program[1])
	if sizes == nil {
		return "nil"
	}
	pkg := types.NewPackage("example.com/a", "a")
	rounded := types.NewStruct([]*types.Var{
		types.NewField(0, pkg, "a", types.Typ[types.Int64], false),
		types.NewField(0, pkg, "b", types.Typ[types.Int8], false),
	}, nil)
	return fmt.Sprint(sizes.Sizeof(types.Typ[types.Uintptr]), sizes.Alignof(types.Typ[types.Int64]), sizes.Sizeof(rounded))
}

// architectures are what SizesFor knows for either compiler, and three
// that it does not know.
var architectures = strings.Fields("386 alpha amd64 amd64p32 arm armbe arm64 arm64be ia64 loong64 m68k " +
	"mips mipsle mips64 mips64le mips64p32 mips64p32le nios2 ppc ppc64 ppc64le riscv riscv64 s390 s390x " +
	"sh shbe sparc sparc64 wasm AMD64 x86 arm64p32")

// sizedLeaves are programs of types whose sizes and alignments differ.
var sizedLeaves = []string{
	"basic:1", "basic:3", "basic:4", "basic:5", "basic:6", "basic:2", "basic:12", "basic:13", "basic:14",
	"basic:15", "basic:16", "basic:17", "basic:18", "basic:2 slice", "iface:0:0", "basic:1 pointer",
	"basic:6 array:0", "struct:0", "basic:4 array:3", "basic:6 field:1:a:0 basic:3 field:1:b:0 struct:2",
	"tname:4:align64 struct:0 named", "basic:16 tname:1:C swap named",
}

// writtenSizes are programs written by hand for what the pairs of
// sizedLeaves and the random programs rarely make.
var writtenSizes = []string{
	// The empty struct that is aligned to eight bytes, and those that
	// are not it.
	"tname:5:align64 struct:0 named", "tname:1:align64 struct:0 named", "tname:4:Align64 struct:0 named",
	"tname:0:align64 struct:0 named", "tname:4:align64 basic:3 field:4:x:0 struct:1 named",
	"tname:4:align64 struct:0 named alias:1:A", "tname:4:align64 struct:0 named array:2",
	"basic:3 field:1:a:0 tname:4:align64 struct:0 named field:1:b:0 struct:2",
	"tname:4:align64 basic:3 named", "struct:0 alias:4:align64",
	// Arrays that are too large, each way Go finds that out.
	"basic:3 array:9223372036854775807", "basic:4 array:4611686018427387904", "basic:4 array:4611686018427387903",
	"basic:3 array:4611686018427387905 array:2", "basic:3 array:4611686018427387905 array:2 array:2",
	"basic:3 array:4611686018427387905 array:2 field:1:a:0 basic:3 field:1:b:0 struct:2",
	"basic:6 field:1:a:0 basic:3 array:9223372036854775796 field:1:b:0 struct:2 array:2",
	"basic:6 field:1:a:0 basic:3 field:1:b:0 struct:2 array:1024819115206086201",
	"basic:6 field:1:a:0 basic:3 field:1:b:0 struct:2 array:576460752303423488",
	"basic:6 field:1:a:0 basic:3 field:1:b:0 struct:2 array:576460752303423489",
	"basic:2 array:-1", "basic:2 array:-5 array:3", "struct:0 array:9223372036854775807", "basic:6 array:0 array:7",
	// Structs that are too large.
	"basic:3 array:9223372036854775807 field:1:a:0 basic:3 field:1:b:0 struct:2",
	"basic:3 array:9223372036854775807 field:1:a:0 basic:6 field:1:b:0 basic:3 field:1:c:0 struct:3",
	"basic:3 array:9223372036854775807 field:1:a:0 basic:3 field:1:b:0 basic:3 field:1:c:0 struct:3",
	"basic:3 array:4611686018427387904 field:1:a:0 basic:3 array:4611686018427387904 field:1:b:0 " +
		"basic:3 field:1:c:0 basic:3 field:1:d:0 struct:4",
	"basic:3 array:9223372036854775807 field:1:a:0 struct:0 field:1:b:0 struct:2",
	"basic:3 array:9223372036854775806 field:1:a:0 struct:0 field:1:b:0 struct:2",
	"basic:3 array:9223372036854775800 field:1:a:0 basic:4 field:1:b:0 struct:2",
	"basic:3 array:9223372036854775801 field:1:a:0 basic:6 field:1:b:0 struct:2",
	// What is not measured after a field that is too far, and what is.
	"basic:3 array:9223372036854775807 field:1:a:0 basic:4 field:1:b:0 niltype field:1:c:0 basic:3 field:1:d:0 struct:4",
	"basic:3 array:9223372036854775807 field:1:a:0 basic:4 field:1:b:0 basic:3 field:1:c:0 niltype field:1:d:0 struct:4",
	"basic:3 array:9223372036854775807 field:1:a:0 basic:4 field:1:b:0 univ:any tparam:1:P field:1:c:0 basic:20 field:1:d:0 struct:4",
	// The last field of a struct takes a byte for the gc compiler.
	"basic:3 field:1:a:0 struct:0 field:1:b:0 struct:2", "struct:0 field:1:a:0 struct:0 field:1:b:0 struct:2",
	"struct:0 field:1:a:0 basic:3 field:1:b:0 struct:2", "basic:6 field:1:a:0 basic:6 array:0 field:1:b:0 struct:2",
	"basic:3 field:1:a:0 struct:0 field:1:b:0 struct:2 field:1:in:0 struct:0 field:1:c:0 struct:2",
	// What has no size or no alignment.
	"univ:any tparam:1:P", "univ:any tparam:1:P alias:1:A", "univ:any tparam:1:P pointer", "niltype tparam:1:P",
	"univ:any tparam:1:P array:0", "univ:any tparam:1:P array:2", "univ:any tparam:1:P field:1:a:0 struct:1",
	"univ:any tparam:1:P slice", "basic:2 basic:17 union:2:10", "basic:2 basic:17 union:2:10 field:1:a:0 struct:1",
	"basic:2 union:1:0 array:0", "basic:24", "basic:24 array:3", "basic:24 array:0", "basic:20 array:0", "basic:20 array:2",
	"basic:24 field:1:a:0 struct:1", "basic:3 field:1:a:0 basic:24 field:1:b:0 struct:2",
	"basic:24 field:1:a:0 basic:3 field:1:b:0 struct:2", "basic:25 field:1:a:0 struct:1", "basic:0 array:3",
	"niltype field:1:a:0 struct:1", "basic:3 field:1:a:0 niltype field:1:b:0 struct:2",
	"niltype field:1:a:0 basic:3 field:1:b:0 struct:2",
	// The types of untyped constants under a name.
	"basic:23 tname:1:T swap named array:3", "basic:24 alias:1:A", "basic:24 alias:1:A field:1:a:0 struct:1",
	"basic:23 tname:1:T swap named field:1:a:0 basic:3 field:1:b:0 struct:2",
	// Defined types without an underlying type, and of each other.
	"tname:1:T niltype named", "tname:1:T niltype named array:3", "tname:1:T niltype named alias:1:A",
	"basic:3 field:1:a:0 tname:1:T niltype named field:1:b:0 struct:2",
	"tname:1:List niltype named dup pointer field:1:next:0 basic:3 field:1:v:0 struct:2 setunder",
	"tname:1:List niltype named dup pointer field:1:next:0 basic:3 field:1:v:0 struct:2 setunder array:3",
	"tname:1:T basic:16 named alias:1:A array:2", "tname:1:T basic:6 field:1:a:0 struct:1 named alias:1:A",
	// Words of every kind.
	"basic:2 basic:17 map", "basic:2 chan:0", "sig:0:0:0:0:0:0", "tuple:0", "basic:2 param:0:x tuple:1",
	"univ:error", "univ:comparable", "basic:2 iface:0:1", "basic:15 array:3", "basic:16 array:3",
}

// lengths are the lengths of arrays in random programs of sizes.
var lengths = []int64{-1, 0, 1, 1, 2, 2, 3, 5, 1 << 31, 1<<32 + 1, 1 << 60, 1 << 61, 1<<61 + 1, 1 << 62,
	1<<62 + 1, math.MaxInt64 / 3, math.MaxInt64 - 8, math.MaxInt64}

// sized returns a random program that makes a type for its size.
func (r *recorder) sized(depth int) []string {
	random := r.sizes
	if depth <= 0 || random.IntN(8) == 0 {
		if random.IntN(12) == 0 {
			return strings.Fields(writtenSizes[random.IntN(len(writtenSizes))])
		}
		return strings.Fields(sizedLeaves[random.IntN(len(sizedLeaves))])
	}
	depth--
	switch random.IntN(8) {
	case 0, 1:
		length := lengths[random.IntN(len(lengths))]
		if random.IntN(3) > 0 {
			length = int64(random.IntN(4))
		}
		return append(r.sized(depth), fmt.Sprint("array:", length))
	case 2:
		name := []string{"T", "align64"}[random.IntN(2)]
		program := []string{fmt.Sprintf("tname:%d:%s", []int{1, 4, 5}[random.IntN(3)], name)}
		return append(append(program, r.sized(depth)...), "named")
	case 3:
		return append(r.sized(depth), "alias:1:A")
	}
	count := 1 + random.IntN(4)
	var program []string
	for i := range count {
		program = append(program, r.sized(depth)...)
		program = append(program, fmt.Sprintf("field:1:f%d:0", i))
	}
	return append(program, fmt.Sprint("struct:", count))
}

// fixedSizes records the sizes that every recording has: what SizesFor
// knows, every pair of sizedLeaves as fields around each other and as
// the element of an array, and writtenSizes.
func (r *recorder) fixedSizes() {
	for _, compiler := range []string{"gc", "gccgo", "GC", "source"} {
		for _, arch := range architectures {
			r.record("sizesfor", []string{compiler, arch}, observeSizesFor)
		}
	}
	for _, first := range sizedLeaves {
		for _, second := range sizedLeaves {
			around := strings.Fields(first + " field:1:a:0 " + second + " field:1:b:0 " + first + " field:1:c:0 struct:3")
			r.record("size", around, observeSize)
			elem := strings.Fields(first + " field:1:a:0 " + second + " field:1:b:0 struct:2 array:3")
			r.record("size", elem, observeSize)
		}
	}
	for _, program := range writtenSizes {
		r.record("size", strings.Fields(program), observeSize)
	}
}
