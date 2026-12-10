package main

// enclosingSeeds are Go files written by hand for the nodes and tokens
// that astutil.PathEnclosingInterval treats in a way of their own, which
// the seeds of the folding ranges do not have.
var enclosingSeeds = []string{
	"package p\n\nvar a [5]int\nvar b [...]string\nvar c []*T\nvar d map[K]chan<- V\nvar e <-chan int\nvar f chan int\n",
	"package p\n\nfunc (r *T) M[P any](x, y int, z ...string) (a int, err error) {\n\treturn\n}\n",
	"package p\n\n// F is.\nfunc F() {}\n\nfunc (T) G() {}\n\nfunc H()\n",
	"package p\n\nfunc f() {\n\tx := y.(int)\n\tswitch v := x.(type) {\n\tdefault:\n\t\t_ = v\n\t}\n\tfor range c {\n\t}\n\tfor k, v := range m {\n\t\t_, _ = k, v\n\t}\n\tfor i := 0; i < 3; i++ {\n\t}\n}\n",
	"package p\n\nfunc f() {\nL:\n\tfor {\n\t\tbreak L\n\t\tcontinue L\n\t\tgoto L\n\t}\n\tc <- 1\n\tx += -y\n\tx--\n\tdefer g()\n\tgo g()\n\tg(a, b...)\n\t_ = s[1:2:3]\n\t_ = s[i]\n\t_ = m[K, V]{}\n\t_ = (x)\n\t_ = *p\n\t_ = &T{a: 1}\n}\n",
	"package p\n\ntype T struct {\n\t// A is.\n\tA int `tag` // a\n\tB, C string\n\tD\n}\n\ntype I interface {\n\tM()\n\t~int | string\n}\n\ntype G[P any, Q comparable] = map[P]Q\n",
	"package p\n\nimport (\n\t\"fmt\"\n\tx \"os\"\n)\n\nimport . \"io\"\n\nconst (\n\tA = iota // a\n\tB\n)\n\nvar s = `raw\r\nstring` + \"\\u00e9\" + 'x' + 1.5i\n",
	"package p\n\nvar f = func(x int) int { return x * 2 }\nvar g = struct{ a int }{1}\nvar h = []int{1, 2, 3}\nvar i = x.y.z\nvar j = f[int]\n",
	"package p\n\nfunc f() {\n\tselect {\n\tcase x := <-c:\n\t\t_ = x\n\tcase c <- 1:\n\tdefault:\n\t}\n\tif x := 1; x > 0 {\n\t} else {\n\t}\n\t;\n\tvar y int\n\t_ = y\n}\n",
	"// Package p is.\npackage p // here\n\n/* a */ var x = 1 /* b */\n",
	"\n\n  package p\n\nvar x int\n\n\n",
	"package p\n\nvar x = a +\n\tb *\n\tc\n",
	"package p\n\nfunc f() {\n\tfor range x {\n\t}\n\tvar _ = [2]func(){}\n\tvar _ interface{}\n\tvar _ struct{}\n}\n",
}

// enclosingEverywhere are short Go files of which every empty part
// and every part of five bytes is asked about, for tokens that random
// parts seldom meet: an import with a comment above it and an empty
// path, which a part next to it encloses inexactly, a raw string with
// carriage returns, which Go's token of it is shorter than, channel
// types, identifiers the parser makes up, clauses without a case,
// labels, methods of an interface, blocks without braces and
// declarations without parentheses.
var enclosingEverywhere = []string{
	"package p\n\nimport (\n// d\n;\n)\n",
	"package p\n\nimport (\n// d\n(\n)\n",
	"package p\n\nvar s = `a\r\nb\r\n` + x\n",
	"package p\n\nvar a <-chan int\nvar b chan<- int\nvar c chan int\n",
	"package p\n\nvar = 1\nfunc () {}\ntype struct{}\n",
	"package p\n\nfunc f() {\n\tselect {\n\tdefault:\n\t}\nL:\n\tgoto L\n}\n",
	"package p\n\ntype I interface {\n\tM(x int) bool\n}\n\nvar x int\nconst c = 1\n",
	"package p\n\nfunc f() {\n\tif x\n\tfor\n",
	"package p\n\nfunc f() { switch x := y.(type) {\n\tcase int:\n\t}\n",
}
