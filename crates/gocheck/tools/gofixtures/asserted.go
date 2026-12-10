package main

// asserts are declarations of one file of package p that write type
// assertions.
var asserts = []string{
	// What an assertion gives: a value with the type asked for, and
	// with a second variable whether it has it.
	`var x any
var a = x.(int)
var b, ok = x.(string)
var c int = x.(int)
var d, e = x.(int)
var f, g int = x.(int)
var h, i, j = x.(int)
var k = (x).(int)
var l = x.(any).(int)
var m = x.(int) + 1
var n = x.(int) == 1
var o bool = x.(bool)
var p string = x.(int)`,
	// What is no interface.
	`var n int
var a = n.(int)
const c = 1
var b = c.(int)
var d = nil.(int)
var e = 1.(int)
var f = "s".(string)
var s []any
var g = s.(int)
var h = s[0].(int)
type T struct{}
var t T
var i = t.(T)
var j = T.(int)
var k = T{}.(T)`,
	// The type switch form outside a switch, and what is asked for
	// that is no valid type.
	`var x any
var a = x.(type)
var b = x.(undefined)
var c = x.(1)
var d = x.([...]int)
var e = x.(x)
var f = x.(interface{ int })
var g = x.(comparable)
var h = x.(int[int])
var i = x.(map[[]int]int)
var j = x.(*undefined)
var k = undefined.(int)`,
	// To an interface every assertion is possible.
	`type I interface{ m() }
type J interface{ m(int) }
var i I
var a = i.(J)
var b = i.(error)
var c = i.(interface{ n() })
var d = i.(any)
var e, ok = i.(J)
var x any
var f = x.(I)`,
	// To a type without the methods of the interface.
	`type I interface{ m() }
type T struct{}
var i I
var a = i.(T)
var b = i.(*T)
var c = i.(int)
var d = i.(*I)
var e = i.(struct{ m func() })
var f = i.(struct{ M func() })
var g = i.([]I)
var h, ok = i.(T)
var j = error(nil).(T)
var k = error(nil).(string)`,
	// Embedded interfaces bring their methods to a struct.
	`type I interface{ m() }
type J interface{ m(int) }
type K interface{ M() }
type L interface{ m() }
var i I
type S struct{ I }
type P struct{ *S }
type W struct{ J }
type A struct{ I; L }
type B struct{ K }
type C struct{ I; m int }
var a = i.(S)
var b = i.(*S)
var c = i.(P)
var d = i.(W)
var e = i.(A)
var f = i.(B)
var g = i.(C)
var h = i.(struct{ I })
var j = i.(struct{ J })
var k = K(nil).(struct{ L })`,
	// Interfaces of several methods, and the first that is missing.
	`type I interface{ m(); n() int; o(string) }
type J interface{ n() int }
type K interface{ o(int) }
var i I
var a = i.(struct{ J })
var b = i.(struct{ J; K })
var c = i.(struct{ I })
var d = i.(struct{ m, n, o int })
var e = i.(struct{ n func() int })`,
	// What is asserted of names and aliases.
	`type A = any
var y A
var a = y.(int)
type E = error
var e E
var b = e.(string)
type B = undefined
var z B
var c = z.(int)
type I interface{ I }
var i I
var d = i.(int)
type N int
var n N
var f = n.(N)
type P *any
var p P
var g = p.(int)
var h = (*p).(int)`,
	// Where a value of an assertion is used.
	`var x any
var a [x.(int)]int
var b x.(int)
const c = x.(int)
var d = []int{x.(int)}
var e = map[string]int{x.(string): 1}
var f = x.([]int)[1:]
var g = x.(struct{ f int }).f
var h = x.(map[int]int)[1]
var i, ok = x.(map[int]int)[1]
var j = &x.(int)
var k = *x.(*int)
var l = x.(func())
var m = x.(chan int)
var n = <-x.(chan int)
var o = -x.(int)
var p = x.(int) << 1`,
	// The type asked for is still being declared.
	`var x any
type T [(x.(T))[0]]int
type U [(x.(*U))[0]]int
type V struct{ f [len(x.(V).g)]int; g string }
type W [unsafe.Sizeof(x.(W))]int
type X [(x.([]X))[0][0]]int
type Y struct{ f [(x.(Y)).g]int; g int }`,
	// The order of the values, and the place of an error.
	`var a = x.(int)
var x any = b
var b = 1
var c = x.(T)
type T struct{ x int }
var d = x.(T).x
var e = x.(T).y
var f = (x.(T)).x
var g = x.(I).m
var h = I.m
type I interface{ m() }`,
	// Constants that inherit an assertion.
	`var x any
const (
	a = x.(int)
	b
)
var (
	c, d = x.(int)
	e, f
)`,
}

// assertedPackages are packages of several files that write type
// assertions.
var assertedPackages = [][]string{
	{"package p\n\nvar x any\nvar a = x.(T)\n", "package p\n\ntype T struct{ I }\ntype I interface{ m() }\n"},
	{"package p\n\nvar i I\nvar a = i.(T)\n", "//go:build go1.17\n\npackage p\n\ntype I interface{ m(); int }\ntype T int\n"},
	{"package p\n\nvar a = x.(func())()\nvar x any\n"},
	{"package p\n\nvar a = x.(int)\n//line y.go:3\nvar b = x.(struct{ m int })\n", "package p\n\ntype I interface{ m() }\nvar x I\n"},
}
