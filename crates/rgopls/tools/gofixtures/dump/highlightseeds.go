package main

// highlightSeeds are files with each kind of thing gopls highlights:
// the uses of a name as reads and writes, the results and exits of a
// function, the branches of a loop and of a switch, an import and
// its uses, the cases where it highlights nothing, and what a round
// of deliberate breaks found the others to lack.
var highlightSeeds = []string{
	// Names: reads, writes, fields, literals with keys, pointers.
	`package p

type T struct {
	a, b int
	next *T
}

var g, h = 1, 2

const c = 3

func f(x int, t *T) int {
	y := x + g
	y++
	t.a = y
	*t = T{a: c, b: y}
	u := &T{a: 1}
	u.next.b = h
	(*u).a, g = 2, 3
	var ch chan int
	ch <- y
	for i, v := range []int{x} {
		y += i + v
	}
	return y + undefined + undefined
}
`,
	// The exits and the results of a function.
	`package p

func two(a int) (n int, err error) {
	if a > 0 {
		return a, nil
	}
	g := func() (int, string) {
		return 1, "s"
	}
	_, _ = g()
	return two(a + 1)
}

func one(a, b int) (x, y int, z string) {
	return a, m[a], T{k: b}.s
}

func none() {
	return
}

var m map[int]int

type T struct {
	k int
	s string
}
`,
	// Loops with their branches, labelled and not.
	`package p

func loops(xs []int) {
outer:
	for i := 0; i < 3; i++ {
		for range xs {
			if i > 1 {
				continue outer
			}
			break
		}
		switch i {
		case 1:
			continue
		case 2:
			break outer
		default:
			break
		}
		select {
		default:
			continue
		}
		func() {
			for {
				break
			}
		}()
		break missing
	}
	for {
		continue
	}
}
`,
	// Switches with their breaks, labelled and not.
	`package p

func switches(x any, n int) {
top:
	switch n {
	case 1:
		break
	case 2:
		for {
			break top
		}
	case 3:
		switch y := x.(type) {
		case int:
			_ = y
			break
		case string, bool:
			_ = y
			break top
		}
	}
	switch {
	default:
		select {
		default:
			break
		}
	}
}
`,
	// Imports and their uses, with and without a name.
	`package p

import (
	"fmt"
	str "strings"
	. "math"
	_ "os"
)

func use() {
	fmt.Println(str.ToUpper("a"), Pi)
	var fmt int
	_ = fmt
}

var _ = fmt.Sprint(str.Repeat("b", 2))
`,
	// Calls with a format, which gopls highlights with their operands.
	`package p

func logf(format string, args ...any) {}

func note(n int, s string) {
	logf("%d of %s", n, s)
	logf("plain", n)
	logf(s, n)
	logf("%[2]*[1]d %% %v", n, 3, s)
	logf("%d", logf)
}
`,
	// Methods, embedded fields, labels and names in other scopes.
	`package p

type Base struct{ id int }

func (b *Base) ID() int { return b.id }

type Wide struct {
	Base
	name string
}

func (w Wide) Name() string {
	_ = w.Base.id
	_ = w.ID()
	f := w.Name
	return f() + w.name
}

func shadow(name string) string {
	{
		name := name + "x"
		_ = name
	}
again:
	if name == "" {
		goto again
	}
	return name
}
`,
	// Broken code and other alphabets.
	`package p

func größe(ä int) (ö int) {
	ö = ä + ä /* ä */
	return ö
}

func broken(x int) int {
	if x > {
		return x.
	}
	for {
		break
`,
	// What files made at random seldom have: branches to labels
	// that are not declared, a continue to a labelled switch, goto
	// and fallthrough, a labelled loop inside another, writes through
	// parentheses, literals of pointers, a format for a function that
	// is not variadic, indexes one after another and one too large,
	// flags, and a raw string with a backslash, where gopls loses its
	// place.
	`package p

type T struct{ a int }

func flows(xs []int, n int) {
	for {
		break nowhere
	}
	for range xs {
		continue nowhere
	}
	switch n {
	case 1:
		break nowhere
	}
sw:
	switch n {
	case 1:
		for {
			continue sw
		}
	case 2:
		fallthrough
	default:
		goto sw
	}
far:
	for {
	near:
		for range xs {
			if n > 0 {
				break far
			}
			continue near
		}
		for {
			switch {
			case n > 1:
				fallthrough
			default:
				goto far
			}
		}
	}
}

func writes(p *T, x int) {
	(x) = 1
	(x)++
	(*p).a = x
	(p.a) = 2
	_ = []*T{{a: x}, {a: 1}}
	_ = map[string]*T{"k": {a: 2}}
}

func two(format string, n int) {}

func logf(format string, args ...any) {}

func formats(n int) {
	two("%d", n)
	logf("%[1][2]d %[2]*[1]d", n, 2)
	logf("%[1]d %[1]x %[3]d", n, n)
	logf("%d %d", (n), logf)
	logf("% d|%-5d|%+d|%#x|%05d", n, n, n, n, n)
	logf("%[4294967297]d %d", n)
}
` + "\nvar _ = func(n int) { logf(`%[1]d \\q %[1]x %[2]d`, n, n) }\n",
}
