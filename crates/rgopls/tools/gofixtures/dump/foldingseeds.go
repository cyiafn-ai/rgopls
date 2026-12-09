package main

// foldingSeeds are Go files written by hand for each rule of gopls's
// folding ranges, and for what edited files of gopls do not reach. A
// carriage return and a character outside ASCII are written as escapes.
var foldingSeeds = []string{
	"",
	"package p\n",
	"package p",
	"package\n",
	"package p\n\nfunc f() {\n",
	// Blocks, and brackets with nothing between them.
	"package p\n\nfunc f() {\n\tg()\n}\n",
	"package p\n\nfunc f() {}\n\nfunc g() { }\n\nfunc h() {\n}\n",
	"package p\n\nfunc f() { g() }\n",
	"package p\n\nfunc f() {\n\tif x {\n\t\tg()\n\t} else if y {\n\t\th()\n\t} else {\n\t\ti()\n\t}\n\tfor {\n\t}\n\tfor range x {\n\t\tg()\n\t}\n\t{\n\t\tg()\n\t}\n}\n",
	"package p\n\nfunc f() {\n\tgo func() {\n\t\tg()\n\t}()\n\tdefer func() {}()\n}\n",
	"package p\n\nfunc f() { if x {\n\tg()\n}}\n",
	"package p\n\nfunc f() {\n\tg() }\n",
	"package p\n\nfunc f() { g()\n}\n",
	// Clauses of a switch and a select.
	"package p\n\nfunc f() {\n\tswitch x {\n\tcase 1:\n\t\tg()\n\tcase 2, 3:\n\tcase 4: g()\n\tdefault:\n\t\tg()\n\t\th()\n\t}\n}\n",
	"package p\n\nfunc f() {\n\tswitch x := y.(type) {\n\tcase int:\n\t\tg(x)\n\tcase nil:\n\t}\n}\n",
	"package p\n\nfunc f() {\n\tselect {\n\tcase <-c:\n\t\tg()\n\tcase c <- 1:\n\tcase x := <-c: g(x)\n\tdefault:\n\t\tg()\n\t}\n}\n",
	"package p\n\nfunc f() {\n\tswitch {\n\tcase x:\n\t\t// c\n\t}\n\tswitch {\n\tcase x: `a`\n\tcase y:`a\nb`\n\t}\n}\n",
	// Calls.
	"package p\n\nvar _ = f()\nvar _ = f(1)\nvar _ = f(1,\n\t2)\nvar _ = f(\n\t1,\n\t2,\n)\nvar _ = f(g(\n\t1),\n)\n",
	"package p\n\nvar _ = f(1, 2)(\n\t3)\nvar _ = f[int](\n\t1,\n)\nvar _ = int(\n\tx,\n)\n",
	"package p\n\nvar _ = f(a...,\n)\nvar _ = f(\n)\n",
	// Composite literals.
	"package p\n\nvar _ = T{}\nvar _ = T{1}\nvar _ = []int{\n\t1,\n\t2,\n}\nvar _ = map[string]T{\n\t\"a\": {\n\t\t1,\n\t},\n\t\"b\": {},\n}\nvar _ = T{1,\n\t2}\n",
	"package p\n\nvar _ = [...]T{{\n\t1}, {2,\n}}\n",
	// Field lists: parameters, results, type parameters, structs,
	// interfaces.
	"package p\n\nfunc f(a int, b string) (c int, err error) { return }\n\nfunc g(\n\ta int,\n\tb string,\n) (\n\tc int,\n\terr error,\n) {\n\treturn\n}\n",
	"package p\n\nfunc f[T any, U comparable](x T) {}\n\nfunc g[\n\tT any,\n\tU comparable,\n](\n\tx T,\n) {\n}\n",
	"package p\n\ntype T struct{}\n\ntype U struct {\n\ta int\n\tb string `json:\"b\"`\n}\n\ntype I interface {\n\tM(\n\t\tx int,\n\t) error\n\tU\n}\n\ntype E interface{}\n\ntype G[T any] struct{ x T }\n",
	"package p\n\nfunc (t T) m() {}\n\nfunc (\n\tt T,\n) n() {\n}\n\nvar f func(int) int\n\nvar g func(\n\tint,\n) (\n\tint,\n)\n",
	"package p\n\nfunc f() int { return 1 }\n\nfunc g(int)\n\ntype F func()\n",
	"package p\n\ntype T[P (C)] struct{}\n\ntype U[P *C,\n] struct{}\n\ntype V[P interface{ ~int }] int\n\ntype W[P(\n\tC)] struct{}\n",
	// Declarations in parentheses.
	"package p\n\nimport \"a\"\n\nimport (\n\t\"b\"\n\t\"c\"\n)\n\nimport ()\n\nimport (\"d\")\n\nimport (\n)\n",
	"package p\n\nconst (\n\ta = 1\n\tb = 2\n)\n\nvar (\n\tx int\n)\n\ntype (\n\tT int\n\tU struct {\n\t\ta int\n\t}\n)\n\nvar ()\n\nconst (c = 1)\n",
	"package p\n\nimport (`a`)\n\nimport (`b`\n)\n\nimport (\n`c`)\n",
	// Raw strings, also where another range starts at the same place.
	"package p\n\nvar a = `x`\nvar b = `x\ny`\nvar c = \"x\"\nvar d = ``\nvar e = '`'\nvar f = `\n`\n",
	"package p\n\nvar _ = f(`x`)\nvar _ = f(`x\ny`)\nvar _ = T{`x\ny`}\nvar _ = f(`a`, `b\nc`)\nvar _ = f(g(`x\ny`))\n",
	"package p\n\ntype T struct {\n\ta int `json:\"a\"`\n\tb int `x\ny`\n}\n",
	// Comments.
	"// c\npackage p\n",
	"// a\n// b\npackage p\n",
	"// a\n// b\n// c\n\n// d\n\n// e\n// f\npackage p\n",
	"/* a */\npackage p\n",
	"/* a\nb */\npackage p\n",
	"/* a\nb\nc */ /* d */\npackage p\n",
	"/* a */ /* b\nc */\npackage p\n",
	"/* a */\n/* b */\npackage p\n",
	"/* a */ // b\n// c\npackage p\n",
	"package p\n\nfunc f() {\n\t// a\n\t// b\n\tg() // c\n\t// d\n\n\th() /* e\n\tf */\n}\n",
	"package p\n\nfunc f() { // a\n\t// b\n}\n",
	"package p // a\n// b",
	"package p\n/* a\nb */",
	"package p\n\n//go:generate x\n//go:build y\nvar x int\n",
	"/**/\npackage p\n/*\n*/\n/*\n\n*/\n",
	// Carriage returns: Go takes them out of the text of a comment and
	// of a raw string, gopls counts in the text and places in the file.
	"package p\r\n\r\nfunc f() {\r\n\tg()\r\n}\r\n",
	"// a\r\n// b\r\npackage p\r\n",
	"/* a\r\nb */\r\npackage p\r\n",
	"/* a\rb\r\nc */\npackage p\n",
	"/*\r\r a\r\n b\r */ /* c\r */\npackage p\n",
	"/* a */\r\n/* b\r */ // c\r\n// d\r\r\npackage p\r\n",
	"package p\r\n\r\nvar a = `x\r\ny`\r\nvar b = f(`x\r\n`,\r\n\t1)\r\nvar c = T{\r\n\t1,\r\n}\r\n",
	"package p\n\nfunc f() {\r\n\tg()\r}\n\nfunc g() {\n\th(\r\n)\r\n}\n",
	"package p\n\nfunc f(\r\n\ta int,\r\n) {\r\n\tswitch {\r\n\tcase a:\r\n\t\tg()\r\n\t}\r\n}\r\n",
	// Characters that are more than one byte and more than one unit of
	// UTF-16.
	"package p\n\nvar s = \"\u00e9\" + f(\"\u4e16\", `\U0001F600\n\u00e9`, T{\n\t1})\n",
	"// \u00e9\n// \U0001F600 \u4e16\npackage p\n\nfunc \u00e9() { /* \U0001F600\n\u00e9 */ g(\n\t1) }\n",
	"package p\n\nfunc f() { x := \"\U0001F600\"; if x {\n\tg()\n\t}; y := `\U0001F600`; switch { case y: g()\n\tdefault: }}\n",
	// Line comments: gopls reads the line of a place through them, and
	// the start of a line without them.
	"package p\n\n//line x.go:1\nfunc f() {\n\tg()\n}\n",
	"package p\n\n//line x.go:100\nfunc f() {\n\tg()\n}\n",
	"//line x.go:3\npackage p\n\nfunc f() {\n\tg()\n}\n\n// a\n// b\n",
	"package p\n\nfunc f() {\n//line x.go:1\n\tg()\n\th()\n}\n",
	"package p\n\nfunc f() {\n\tg(\n//line x.go:2\n\t\t1,\n\t)\n}\n",
	"package p\n\nfunc f() { /*line x.go:9*/ g()\n}\n",
	"package p\n\n/*line x.go:9*/ // a\n// b\nfunc f() {\n\tg() /*line :1*/ }\n",
	"package p\n\n/*line :7:2*/func f() {\n\tg()\n}\n\nvar _ = T{\n\t1,\n/*line :1*/ }\n",
	"package p\n\n//line :4\nfunc f() {\n\tg()\n}\n\n//line :2\nvar _ = f(\n\t1,\n)\n\n//line :5\ntype T struct {\n\ta int\n}\n",
	"package p\n\nvar _ = f(\n\t1,\n//line :3\n)\n\nvar _ = g(\n\t2,\n//line :8\n)\n",
	"package p\n\n//line :1\n// a\n// b\n\n/* c\n//line :1\nd */\n",
	"package p\n\n//line x.go:0\nfunc f() {\n}\n",
	// Syntax errors: no ranges.
	"package p\n\nfunc f() {\n\tg(\n}\n",
	"package p\n\nfunc f() {\n\tx := `a\n}\n",
	"package p\n\nfunc f() {\n\tg()\n}\n\nfunc\n",
	"package p\n\nvar x = 08\n\nfunc f() {\n\tg()\n}\n",
	"// a\n// b\npackage p\n\nfunc f( {\n}\n",
	"package p\n\x00\nfunc f() {\n\tg()\n}\n",
	"\ufeffpackage p\n\nfunc f() {\n\tg()\n}\n",
	"package p\n\nfunc f() {\n\tg()\n}\n\ufeff",
	// More than twelve ranges, of which some start at one place: the
	// sort is not stable.
	"package p\n\nvar _ = f(`a\nb`, 1)\nvar _ = f(`a\nb`, 1)\nvar _ = f(`a\nb`, 1)\nvar _ = f(`a\nb`, 1)\nvar _ = f(`a\nb`, 1)\nvar _ = f(`a\nb`, 1)\nvar _ = f(`a\nb`, 1)\nvar _ = f(`a\nb`, 1)\nvar _ = f(`a\nb`, 1)\nvar _ = f(`a\nb`, 1)\nvar _ = f(`a\nb`, 1)\nvar _ = f(`a\nb`, 1)\nvar _ = f(`a\nb`, 1)\nvar _ = f(`a\nb`, 1)\n",
	"package p\n\nvar _ = T{`a`}; var _ = f(`b`); var _ = f(g(`c`), T{`d`}); var _ = f(`e`); var _ = T{`f`}; var _ = f(`g`); var _ = f(`h`); var _ = T{`i`}; var _ = f(`j`); var _ = f(`k`); var _ = T{`l`}; var _ = f(`m`, `n`); var _ = f(`o`)\n",
	"package p\n\nimport (`a`)\n\nfunc f() {\n\tswitch {\n\tcase a:`b`\n\tcase c:`d`\n\tcase e:`f`\n\tcase g:`h`\n\tcase i:`j`\n\tcase k:`l`\n\tcase m:`n`\n\tcase o:`p`\n\tcase q:`r`\n\tcase s:`t`\n\tcase u:`v`\n\tcase w:`x`\n\tcase y:`z`\n\t}\n\tg(`1`); g(`2`); g(`3`); g(`4`); g(`5`); g(`6`); g(`7`); g(`8`); g(`9`); g(`10`); g(`11`); g(`12`); g(`13`); g(`14`); g(`15`); g(`16`); g(`17`); g(`18`); g(`19`); g(`20`); g(`21`); g(`22`); g(`23`); g(`24`); g(`25`)\n}\n",
	// Found by a sort that keeps equal elements in order, which Go's
	// does not do here: the comments come first in gopls's list, so
	// the list is not in order when it is sorted.
	"// Copyright 2022 The Go Authors. All rights reserved.\n// Use of this source code is governed by a BSD-style\n// license that can be found in the LICENSE file.\n\npackage misc\n\nimport (\n\t\"testing\"\n\n\t. \"golang.org/x/tools/gopls/internal/test/integration\"\n)\n\nfunc TestEmptyDirectoryFilters_Issue51843(t *testing.T) {\n\tconst src = `\n-- go.mod --\nmodule mod.com\n\ngo 1.12\n-- main.go --\npackage main\n\nfunc main() {\n}\n`\n\n\tWithOptions(\n\t\tSettings{`\n`: []string{\"\"}},\n\t).Run(t, src, func(t *testing.T, env *Env) {\n\t\t// No need to do anything. Issue golang/go#51843 is triggered by the empty\n\t\t// directory filter above.\n\t})\n}",
	"// a\n// b\npackage p\n\n// c\n// d\nvar _ = f(`a\nb`, 1)\nvar _ = T{`a\nb`, 1}\nvar _ = f(`a\nb`, 1)\n\n// e\n// f\nvar _ = f(`a\nb`, T{`c\nd`})\nvar _ = f(`a\nb`, 1)\nvar _ = f(`a\nb`, 1)\nvar _ = T{`a\nb`, 1}\nvar _ = f(`a\nb`, 1)\n\n/* g\nh */\nvar _ = f(`a\nb`, 1)\nvar _ = f(`a\nb`, 1)\nvar _ = f(`a\nb`, 1)\n// i\n// j\n",
}
