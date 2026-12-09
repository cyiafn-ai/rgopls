// Command gobench times go/types on the cases of examples/bench and
// prints the same lines, so that the two outputs join line by line.
//
//	(cd crates/gotypes/tools/gobench && GOTOOLCHAIN=go1.27.0 go run .)
//
// The lines of held/ are the bytes of heap that the case holds after a
// collection. The texts of the names are made before and are not counted.
// There is no store/new: Go makes its universe once for a process.
package main

import (
	"go/token"
	"go/types"
	"runtime"
	"strconv"

	"rgopls.local/stopwatch"
)

const (
	count = 1000
	many  = 100000
)

var (
	intType   = types.Typ[types.Int]
	errorType = types.Universe.Lookup("error").Type()
)

func texts(prefix string, count int) []string {
	out := make([]string, count)
	for at := range out {
		out[at] = prefix + strconv.Itoa(at)
	}
	return out
}

func param(name string, typ types.Type) *types.Var {
	return types.NewParam(token.NoPos, nil, name, typ)
}

// declared is a package that declares a variable of type int under each
// of names.
func declared(names []string) (*types.Package, *types.Scope) {
	pkg := types.NewPackage("example.com/p", "p")
	scope := pkg.Scope()
	for _, name := range names {
		scope.Insert(types.NewVar(token.NoPos, pkg, name, intType))
	}
	return pkg, scope
}

// signature is func(a int, b string) (bool, error).
func signature() *types.Signature {
	params := types.NewTuple(param("a", intType), param("b", types.Typ[types.String]))
	results := types.NewTuple(param("", types.Typ[types.Bool]), param("", errorType))
	return types.NewSignatureType(nil, nil, nil, params, results, false)
}

var fieldNames = [...]string{"f0", "f1", "f2", "f3", "f4", "f5", "f6", "f7"}

// record is a struct of the fields f0 to f7 of these types.
func record(pkg *types.Package, typs [8]types.Type) *types.Struct {
	fields := make([]*types.Var, len(fieldNames))
	for at, name := range fieldNames {
		fields[at] = types.NewField(token.NoPos, pkg, name, typs[at], false)
	}
	return types.NewStruct(fields, nil)
}

// strukt is a struct of eight fields of type int.
func strukt(pkg *types.Package) *types.Struct {
	return record(pkg, [8]types.Type{intType, intType, intType, intType, intType, intType, intType, intType})
}

// mixed is a struct of seven fields of different sizes and of last.
func mixed(pkg *types.Package, last types.Type) *types.Struct {
	return record(pkg, [8]types.Type{types.Typ[types.Bool], types.Typ[types.Int64], types.Typ[types.String],
		types.NewSlice(intType), types.NewArray(types.Typ[types.Int32], 4), types.NewPointer(intType),
		anyType, last})
}

var methodNames = [...]string{"m0", "m1", "m2", "m3", "m4"}

func methods(pkg *types.Package, sig *types.Signature) []*types.Func {
	funcs := make([]*types.Func, len(methodNames))
	for at, name := range methodNames {
		funcs[at] = types.NewFunc(token.NoPos, pkg, name, sig)
	}
	return funcs
}

// namedOver is the defined type text over under.
func namedOver(pkg *types.Package, text string, under types.Type) *types.Named {
	return types.NewNamed(types.NewTypeName(token.NoPos, pkg, text, nil), under, nil)
}

// withMethods gives typ the five methods of type sig.
func withMethods(pkg *types.Package, typ *types.Named, sig *types.Signature) *types.Named {
	for _, method := range methods(pkg, sig) {
		typ.AddMethod(method)
	}
	return typ
}

// named is the defined type text over int with five methods.
func named(pkg *types.Package, text string, sig *types.Signature) *types.Named {
	return withMethods(pkg, namedOver(pkg, text, intType), sig)
}

var kept types.Type

// composites makes count times a map, a pointer to it, a slice of those,
// an array of those and a channel of those.
func composites(count int) int {
	made := 0
	for at := range count {
		pointer := types.NewPointer(types.NewMap(types.Typ[types.String], intType))
		array := types.NewArray(types.NewSlice(pointer), int64(at))
		kept = types.NewChan(types.SendRecv, array)
		made += 5
	}
	return made
}

func plain() *types.Signature {
	return types.NewSignatureType(nil, nil, nil, nil, nil, false)
}

func making(names []string) {
	stopwatch.Report("declare/1000", func() int {
		_, scope := declared(names)
		return scope.Len()
	})
	stopwatch.Report("types/make", func() int { return composites(count) })
	stopwatch.Report("signature/make", func() int {
		for range count {
			kept = signature()
		}
		return count
	})
	stopwatch.Report("struct/make", func() int {
		pkg := types.NewPackage("example.com/p", "p")
		for range count {
			kept = strukt(pkg)
		}
		return count
	})
	stopwatch.Report("named/make", func() int {
		pkg := types.NewPackage("example.com/p", "p")
		sig := plain()
		for _, name := range names {
			kept = named(pkg, name, sig)
		}
		return len(names)
	})
}

// asked is the names a function body asks for: every other one is
// declared in the package and the rest are predeclared.
func asked(names []string) []string {
	universe := [...]string{"int", "string", "len", "true", "nil", "error", "append", "bool"}
	out := make([]string, len(names))
	for at, name := range names {
		if at%2 == 1 {
			name = universe[at/2%len(universe)]
		}
		out[at] = name
	}
	return out
}

func looking(names []string) {
	_, scope := declared(names)
	direct := func(texts []string) int {
		found := 0
		for _, text := range texts {
			if scope.Lookup(text) != nil {
				found++
			}
		}
		return found
	}
	others := texts("other", len(names))
	stopwatch.Report("lookup/hit", func() int { return direct(names) })
	stopwatch.Report("lookup/miss", func() int { return direct(others) })
	inner := scope
	for range 4 {
		inner = types.NewScope(inner, token.NoPos, token.NoPos, "")
	}
	mixed := asked(names)
	stopwatch.Report("lookup/parent", func() int {
		found := 0
		for _, text := range mixed {
			if _, obj := inner.LookupParent(text, token.NoPos); obj != nil {
				found++
			}
		}
		return found
	})
}

func writing() {
	pkg, scope := declared(texts("name", 1))
	sig := signature()
	defined := named(pkg, "T", sig)
	scope.Insert(defined.Obj())
	var deep types.Type = intType
	for range count {
		deep = types.NewPointer(deep)
	}
	cases := []struct {
		name string
		typ  types.Type
	}{
		{"text/basic", intType},
		{"text/map", types.NewMap(types.Typ[types.String], types.NewSlice(types.NewPointer(defined)))},
		{"text/signature", sig},
		{"text/struct", strukt(pkg)},
		{"text/interface", types.NewInterfaceType(methods(pkg, plain()), nil)},
		{"text/named", defined},
		{"text/deep", deep},
	}
	for _, c := range cases {
		stopwatch.Report(c.name, func() int { return len(types.TypeString(c.typ, nil)) })
	}
	objects := []struct {
		name string
		obj  types.Object
	}{
		{"object/var", scope.Lookup("name0")},
		{"object/func", methods(pkg, sig)[0]},
		{"object/type", defined.Obj()},
	}
	for _, c := range objects {
		stopwatch.Report(c.name, func() int { return len(types.ObjectString(c.obj, nil)) })
	}
}

// generic is the function type func[S ~[]E, E any](s S) E.
func generic(pkg *types.Package) *types.Signature {
	elem := types.NewTypeParam(types.NewTypeName(token.NoPos, pkg, "E", nil), anyType)
	union := types.NewUnion([]*types.Term{types.NewTerm(true, types.NewSlice(elem))})
	slices := types.NewTypeParam(types.NewTypeName(token.NoPos, pkg, "S", nil), union)
	params, results := types.NewTuple(param("s", slices)), types.NewTuple(param("", elem))
	return types.NewSignatureType(nil, nil, []*types.TypeParam{slices, elem}, params, results, false)
}

// limited is an interface of the five methods and of error, limited to
// the types under int and string, with its type set computed.
func limited(pkg *types.Package) *types.Interface {
	union := types.NewUnion([]*types.Term{types.NewTerm(true, intType), types.NewTerm(true, types.Typ[types.String])})
	return types.NewInterfaceType(methods(pkg, plain()), []types.Type{errorType, union}).Complete()
}

// comparing compares two types of each kind that were made the same way.
func comparing() {
	pkg, _ := declared(nil)
	deep := func() types.Type {
		var deep types.Type = intType
		for range count {
			deep = types.NewPointer(deep)
		}
		return deep
	}
	iface := func() types.Type { return types.NewInterfaceType(methods(pkg, plain()), nil) }
	cases := []struct {
		name string
		x, y types.Type
	}{
		{"same/struct", strukt(pkg), strukt(pkg)},
		{"same/signature", signature(), signature()},
		{"same/interface", iface(), iface()},
		{"same/generic", generic(pkg), generic(pkg)},
		{"same/deep", deep(), deep()},
	}
	for _, c := range cases {
		stopwatch.Report(c.name, func() int { return one(types.Identical(c.x, c.y)) })
	}
	fields := strukt(pkg)
	stopwatch.Report("comparable/struct", func() int { return one(types.Comparable(fields)) })
	stopwatch.Report("sets/compute", func() int {
		made := 0
		for range count {
			kept = limited(pkg)
			made++
		}
		return made
	})
}

// measuring measures a struct of eight int, one of fields of different
// sizes, that one four deep in its last field, and the same with a
// defined type at each level.
func measuring() {
	pkg, _ := declared(nil)
	ints, flat := strukt(pkg), mixed(pkg, types.Typ[types.Int8])
	nested, defined := flat, flat
	for range 3 {
		nested = mixed(pkg, nested)
		defined = mixed(pkg, namedOver(pkg, "N", defined))
	}
	sizes := types.SizesFor("gc", "amd64")
	cases := []struct {
		name string
		typ  types.Type
	}{{"size/struct", ints}, {"size/mixed", flat}, {"size/nested", nested}, {"size/defined", defined}}
	for _, c := range cases {
		stopwatch.Report(c.name, func() int { return int(sizes.Sizeof(c.typ)) })
	}
	stopwatch.Report("size/align", func() int { return int(sizes.Alignof(nested)) })
	fields := make([]*types.Var, nested.NumFields())
	for at := range fields {
		fields[at] = nested.Field(at)
	}
	stopwatch.Report("size/offsets", func() int {
		offsets := sizes.Offsetsof(fields)
		return int(offsets[len(offsets)-1])
	})
}

// one is 1 for yes.
func one(yes bool) int {
	if yes {
		return 1
	}
	return 0
}

func holding() {
	names := texts("name", many)
	before := stopwatch.Heap()
	pkg, scope := declared(names)
	stopwatch.Weigh("held/declare", stopwatch.Heap()-before, scope.Len())
	runtime.KeepAlive(pkg)
	before = stopwatch.Heap()
	signatures := make([]*types.Signature, many)
	for at := range signatures {
		signatures[at] = signature()
	}
	stopwatch.Weigh("held/signature", stopwatch.Heap()-before, len(signatures))
	runtime.KeepAlive(signatures)
	runtime.KeepAlive(names)
	before = stopwatch.Heap()
	made, ctxt, work := instances(many, container, made)
	stopwatch.Weigh("held/instance", stopwatch.Heap()-before, work)
	runtime.KeepAlive(made)
	runtime.KeepAlive(ctxt)
}

func main() {
	holding()
	names := texts("name", count)
	making(names)
	looking(names)
	writing()
	comparing()
	measuring()
	selecting()
	instantiating()
	selectingMethods()
	implementing()
	unifying()
	inferring()
	writingExprs()
}
