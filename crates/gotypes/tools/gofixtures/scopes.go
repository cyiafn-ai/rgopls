package main

import (
	"fmt"
	"go/token"
	"go/types"
	"reflect"
	"slices"
	"strings"
	"unsafe"
)

// show sets from where an object can be seen in its scope. Only the type
// checker sets it in Go, so the recorder writes the unexported field.
func show(obj types.Object, pos token.Pos) {
	field := reflect.ValueOf(obj).Elem().FieldByName("object").FieldByName("scopePos_")
	reflect.NewAt(field.Type(), unsafe.Pointer(field.UnsafeAddr())).Elem().SetInt(int64(pos))
}

// scopes runs a program of scopes and returns the answers of its words.
//
// Scope 0 is the universe, scope 1 the scope of a package, and a scope
// word makes the next. An ins word makes the next object.
//
//	scope:parent:pos:end    make a scope
//	ins:scope:name:pos      declare a new variable that shows from pos
//	again:scope:object      declare an object in a second scope
//	look:scope:name         Lookup
//	lp:scope:name:pos       LookupParent
//	inner:scope:pos         Innermost
//	has:scope:pos           Contains
//	names:scope             Names and Len
//	kids:scope              the children
//	parent:object           the scope an object says it is in
func scopes(_ string, program []string) (answer string) {
	defer func() {
		if recover() != nil {
			answer = "panic"
		}
	}()
	pkg := types.NewPackage("example.com/a", "a")
	list := []*types.Scope{types.Universe, pkg.Scope()}
	var objects []types.Object
	index := func(s *types.Scope) string {
		if s == nil {
			return "-"
		}
		return fmt.Sprint(slices.Index(list, s))
	}
	var out []string
	for _, word := range program {
		parts := strings.Split(word, ":")
		num := func(i int) int { return number(parts[i]) }
		scope := func() *types.Scope { return list[num(1)] }
		switch parts[0] {
		case "scope":
			list = append(list, types.NewScope(scope(), token.Pos(num(2)), token.Pos(num(3)), ""))
		case "ins":
			obj := types.NewVar(token.Pos(num(3)), pkg, parts[2], types.Typ[types.Int])
			show(obj, token.Pos(num(3)))
			objects = append(objects, obj)
			out = append(out, fmt.Sprint(scope().Insert(obj) == nil))
		case "again":
			alt := scope().Insert(objects[num(2)])
			out = append(out, fmt.Sprint(alt == nil))
		case "look":
			out = append(out, fmt.Sprint(slices.Index(objects, scope().Lookup(parts[2]))))
		case "lp":
			in, obj := scope().LookupParent(parts[2], token.Pos(num(3)))
			found := "-"
			if obj != nil {
				found = obj.Name()
				if at := slices.Index(objects, obj); at >= 0 {
					found = fmt.Sprint(at)
				}
			}
			out = append(out, index(in)+"/"+found)
		case "inner":
			out = append(out, index(scope().Innermost(token.Pos(num(2)))))
		case "has":
			out = append(out, fmt.Sprint(scope().Contains(token.Pos(num(2)))))
		case "names":
			out = append(out, fmt.Sprint(scope().Len(), scope().Names()))
		case "kids":
			var kids []string
			for i := range scope().NumChildren() {
				kids = append(kids, index(scope().Child(i)))
			}
			out = append(out, "["+strings.Join(kids, ",")+"]")
		case "parent":
			out = append(out, index(objects[num(1)].Parent()))
		default:
			panic("no word " + word)
		}
	}
	return strings.Join(out, " ")
}

// fixedScopes are programs of scopes that every recording has.
var fixedScopes = []string{
	"names:0 names:1 kids:0 kids:1 lp:1:int:0 lp:1:nil:5 look:0:int look:1:int",
	"scope:1:10:100 scope:2:20:50 scope:2:60:90 scope:3:30:40 kids:1 kids:2 kids:3 kids:4 " +
		"inner:1:5 inner:1:10 inner:1:25 inner:1:35 inner:1:40 inner:1:55 inner:1:60 inner:1:99 inner:1:100 " +
		"inner:2:35 inner:3:35 inner:3:55 inner:5:35 inner:5:30 inner:0:35 has:2:10 has:2:100 has:2:9",
	"scope:1:10:100 ins:2:x:20 ins:2:x:30 ins:1:x:0 ins:2:y:40 names:2 names:1 " +
		"lp:2:x:19 lp:2:x:20 lp:2:x:0 lp:2:y:39 lp:2:y:40 lp:2:z:50 lp:2:int:50 look:2:x look:2:z " +
		"again:1:0 again:1:2 parent:0 parent:2",
	"scope:0:0:0 scope:0:0:0 kids:0 scope:2:1:5 kids:2 inner:2:3 inner:1:3",
	"scope:1:0:0 ins:2:b:1 ins:2:a:2 ins:2:C:3 ins:2:_:4 ins:2:_:5 names:2 look:2:_",
}

// scopeProgram makes a random program of scopes.
func (r *recorder) scopeProgram() []string {
	scopeCount, objectCount := 2, 0
	names := []string{"a", "b", "c", "x", "int", "_", "T"}
	pos := func() int { return r.random.IntN(60) }
	var program []string
	for range 4 + r.random.IntN(24) {
		scope := r.random.IntN(scopeCount)
		name := names[r.random.IntN(len(names))]
		switch choice := r.random.IntN(14); {
		case choice < 3:
			start := pos()
			parent := scope
			if parent == 0 && r.random.IntN(4) > 0 {
				parent = 1
			}
			program = append(program, fmt.Sprintf("scope:%d:%d:%d", parent, start, start+r.random.IntN(40)))
			scopeCount++
		case choice < 6:
			if scope == 0 {
				scope = 1
			}
			program = append(program, fmt.Sprintf("ins:%d:%s:%d", scope, name, pos()))
			objectCount++
		case choice < 7 && objectCount > 0 && scope > 0:
			object := r.random.IntN(objectCount)
			program = append(program, fmt.Sprintf("again:%d:%d", scope, object), fmt.Sprintf("parent:%d", object))
		case choice < 9:
			program = append(program, fmt.Sprintf("lp:%d:%s:%d", scope, name, pos()))
		case choice < 10:
			program = append(program, fmt.Sprintf("look:%d:%s", scope, name))
		case choice < 12:
			program = append(program, fmt.Sprintf("inner:%d:%d", scope, pos()), fmt.Sprintf("has:%d:%d", scope, pos()))
		case choice < 13:
			program = append(program, fmt.Sprintf("names:%d", scope))
		default:
			program = append(program, fmt.Sprintf("kids:%d", scope))
		}
	}
	for scope := 1; scope < scopeCount; scope++ {
		program = append(program, fmt.Sprintf("names:%d", scope), fmt.Sprintf("kids:%d", scope))
	}
	return program
}
