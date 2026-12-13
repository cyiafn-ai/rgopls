// Package ref refers.
package ref

import (
	"unsafe"

	"example.com/refs/mid"
)

// T embeds.
type T struct {
	mid.Holder
	*E
	N, M int
}

// E is embedded.
type E struct{ X int }

func far() string {
	h := mid.Holder{}
	h.Extra++
	return mid.Middle.Name + mid.Both.Right.Name + h.Name + h.Named.Name
}

func locals(v any, n int) int {
	total := n
outer:
	for i := 0; i < n; i++ {
		if i > total {
			break outer
		}
		total += i
	}
	switch x := v.(type) {
	case int:
		total += x
	case T:
		total += x.N + x.X + x.E.X
	case nil:
		_ = x
	}
	type point struct{ x, y int }
	p := point{x: 1}
	f := func(n int) int { return n + total + p.x + p.y }
	return f(total) + len("x") + int(unsafe.Sizeof(total))
}

var (
	t   = T{N: 1, E: &E{X: 2}}
	u   = t.X + t.E.X + t.N + undefined + inS
	ptr *T
	e   error
)

// Pi is about three.
const Pi = 3

var area = Pi * Pi
