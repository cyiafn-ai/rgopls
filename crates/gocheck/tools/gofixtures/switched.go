package main

// switched are declarations of one file of package p with type
// switches and select statements: guards with and without a name,
// clauses of one type, several, nil and none, types twice, types the
// value cannot have, what is no interface or no type, the name used,
// unused or declared again, clauses that send, receive, assign what
// they receive or do none of it, and functions that end in one.
var switched = []string{
	`func f(x any) {
	switch x.(type) {
	case int:
	case string, bool:
	case nil:
	default:
	}
	switch x.(type) {
	}
	switch (x).(type) {
	case (int), ([]string):
	}
}`,
	`type T struct{ n int }

func f(x any, e error) {
	switch v := x.(type) {
	case int:
		_ = v + 1
	case string, error:
		_ = v
	case nil:
		_ = v
	case T:
		_ = v.n
	case *T, nil:
		_ = v
	default:
		_ = v
	}
	switch w := e.(type) {
	case interface{ Error() string }:
		_ = w.Error()
	case nil, nil:
		w = nil
	}
}`,
	`func f(x any) {
	switch v := x.(type) {
	case int:
	}
	switch v := x.(type) {
	}
	switch v := x.(type) {
	case int:
		v = 1
	case string:
		v, w := "", 1
	}
	switch v := x.(type) {
	case int:
	case string:
		_ = v
	default:
	}
	switch _ := x.(type) {
	case int:
	}
	switch v := x.(type) {
	case int:
		_ = func() int { return v }
	}
}`,
	`type A = int

type B int

func f(x any) {
	switch x.(type) {
	case int, int:
	case A:
	case B:
	case nil, (nil):
	case []int:
	case struct{}:
	case []A:
	case struct{}, nil, B:
	case interface{}:
	case any:
	case interface{ m() }:
	case interface{ m() }:
	}
	switch v := x.(type) {
	case int:
		_ = v
	case int:
		_ = v + 1
	case nil:
	case nil:
		_ = v
	}
}`,
	`type T int

func f(x int, t T, p *int, s struct{ any }) {
	switch x.(type) {
	case int:
	case string, undefined:
	}
	switch v := t.(type) {
	case int:
		_ = v + 1
	case string, bool:
		_ = v
	default:
		_ = v.n
	}
	switch p.(type) {
	}
	switch v := s.any.(type) {
	case T:
		_ = v
	}
	switch nil.(type) {
	}
	switch v := 1.(type) {
	}
	switch T.(type) {
	}
	switch v := undefined.(type) {
	case int:
		_ = v
	}
	switch len.(type) {
	}
	switch f(1, 2, nil, s).(type) {
	}
}`,
	`type I interface{ m() }

type T struct{}

type P struct{}

func (*P) m() {}

type W struct{}

func (W) m(int) {}

type F struct{ m int }

type U struct{}

func (U) M() {}

func f(x I, y interface{ I; n() }) {
	switch x.(type) {
	case T:
	case *T:
	case P:
	case *P:
	case W, F, U:
	case int, string:
	case interface{ n() }:
	case error:
	case *I:
	case struct{ I }:
	case nil:
	}
	switch v := y.(type) {
	case P:
		_ = v
	case *P:
		_ = v
	case struct{ I }:
		v.m()
	case struct{ I; U }, T:
		v.n()
	}
	switch (x).(type) {
	case T:
	}
	switch v := I(nil).(type) {
	case T, T:
	case T:
		_ = v
	}
}`,
	`type T struct{}

var x int

const c = 1

func g() {}

func f(e any) {
	switch e.(type) {
	case undefined:
	case 1:
	case x:
	case c, g:
	case g():
	case T{}:
	case []undefined, [c]int, [x]int:
	case e:
	case len:
	case int, 1, int:
	}
	switch v := e.(type) {
	case undefined:
		_ = v + 1
	case x:
		_ = v
	case int, undefined:
		_ = v
	case undefined, int:
		_ = v
	case 1, nil:
		_ = v
	}
}`,
	`func f(x any) {
	switch x.(type) {
	default:
	case int:
	default:
	default:
	}
	switch v := x.(type) {
	default:
		_ = v
	default:
	}
}`,
	`func f(x any) {
	switch x.(type) {
	case int:
		fallthrough
	case string:
		break
	case bool:
		continue
	default:
		fallthrough
	}
	for {
		switch x.(type) {
		case int:
			continue
		case string:
			break
		case bool:
			switch {
			case true:
				fallthrough
			default:
				fallthrough
			}
		case error:
			if true {
				fallthrough
			}
			{
				fallthrough
			}
		case nil:
			func() {
				break
			}()
		}
	}
}`,
	`func f(x any) {
	switch y := x; v := y.(type) {
	case int:
		_ = v
	}
	switch y := x; y.(type) {
	}
	switch z := 1; x.(type) {
	}
	switch x := x; x := x.(type) {
	case int:
		_ = x + 1
	case string:
		_ = x + ""
	}
	switch undefined(); x.(type) {
	}
	switch x++; v := x.(type) {
	}
}`,
	`func a(x any) int {
	switch x.(type) {
	case int:
		return 1
	default:
		return 2
	}
}

func b(x any) int {
	switch x.(type) {
	case int:
		return 1
	}
}

func c(x any) int {
	switch x.(type) {
	case int:
		return 1
	default:
		break
	}
}

func d(x any) int {
	switch x.(type) {
	case int:
		return 1
	default:
		for {
			break
		}
		panic(0)
	}
}

func e(x any) int {
L:
	switch x.(type) {
	case int:
		return 1
	default:
		for {
			break L
		}
	}
}

func g(x any) int {
	switch v := x.(type) {
	case int:
		return v
	case nil:
		goto L
	default:
		if v == nil {
			return 1
		} else {
			return 2
		}
	}
L:
	return 3
}

func h(x any) int {
	switch x.(type) {
	}
}

func i(x any) int {
	switch x.(type) {
	default:
	}
}

func j(x any) int {
M:
	switch x.(type) {
	default:
		select {
		default:
			break M
		}
		return 1
	}
}`,
	`type T int

type v int

func f(x any) {
	switch T := x.(type) {
	case T:
		_ = T
	}
	switch x := x.(type) {
	case int:
		var x string
		_ = x
	case string:
		x := 1
		_ = x
	case bool:
		type x int
	case nil:
		{
			var x int
			_ = x
		}
	case error:
		const x = 1
	}
	switch v := x.(type) {
	case v:
		var w v
		_ = w
	}
	switch int := x.(type) {
	case int:
		var y int
		_ = y
	}
}`,
	`var _ = func(x any) int {
	switch v := x.(type) {
	case int:
		return v
	}
	return 0
}

var a = func() any {
	switch v := b.(type) {
	case int:
		return v + c
	}
	return nil
}()

var b any = c

var c = 1

const k = iota + len([1]int{func() int {
	switch any(nil).(type) {
	case int:
		return iota
	}
	return 0
}()})`,
	`type I interface{ m(int) }

type S struct{ a [len(func() [1]int {
	var i I
	switch v := i.(type) {
	case S:
		_ = v
	case *S:
	case T:
	case U:
	}
	return [1]int{}
}())]int }

func (S) m(undefined) {}

type T struct{}

func (T) m(T) {}

type U = struct{ S }

func f() {
	type L struct{ a [len(func() [1]int {
		switch v := any(nil).(type) {
		case L:
			_ = v
		case []L, I:
		}
		return [1]int{}
	}())]int }
}`,
	`func f(x any) {
	switch v = x.(type) {
	}
	switch a, b := x.(type) {
	}
	switch a.b := x.(type) {
	case int:
		undefined()
	}
	switch x.(type); {
	}
	switch v := x.(int) {
	}
	switch v := x.(type).y {
	}
	switch (x.(type)) {
	}
	switch v := (x.(type)) {
	}
	switch x.(type) {
	case int
	}
	switch x.(type)
	{
	}
}`,
	`func f(x any) {
	_ = x.(type)
	var y = x.(type)
	if x.(type) {
	}
	for x.(type) {
	}
	switch x {
	case x.(type):
	}
	switch v := x.(type) {
	case int:
		switch w := v.(type) {
		}
	case any:
		switch w := v.(type) {
		case string:
			_ = w + ""
		case error:
			switch u := w.(type) {
			case interface{ Error() int }:
			case interface{ Error() string }:
				_ = u
			case struct{}:
			}
		}
	}
}`,
	`func f(ch chan int, x int, ok bool) {
	select {}
	select {
	case <-ch:
	case ch <- 1:
	case v := <-ch:
		_ = v
	case v, ok := <-ch:
		_, _ = v, ok
	case x = <-ch:
	case x, ok = <-ch:
	case (<-ch):
	case v := (<-ch):
		_ = v + 1
	case _ = <-ch:
	case _, _ = <-ch:
	default:
	}
}`,
	`func g() int

func f(ch chan int, x int, ok bool) {
	select {
	case x:
		undefined()
	case x := 1:
		undefined()
	case g():
		_ = undefined
	case x = 1:
	case x, ok = 1, true:
	case x, ok := <-ch, true:
	case v := -<-ch:
	case <-ch + 1:
	case !ok:
	case *(<-ch):
	case ((<-ch)):
		undefined()
	case x += <-ch:
	case x <- <-ch:
	case <-ch <- 1:
	case (ch) <- (<-ch):
	}
}`,
	`func f(ch chan int) {
	select {
	default:
	case <-ch:
	default:
	default:
	}
	select {
	default:
	default:
		undefined()
	}
}`,
	`func f(ch chan int) {
	select {
	case <-ch:
		break
	case ch <- 1:
		continue
	case v := <-ch:
		fallthrough
	default:
		fallthrough
	}
	for {
		select {
		case <-ch:
			continue
		case ch <- 1:
			break
		default:
			switch {
			case true:
				fallthrough
			case false:
			}
		}
	}
L:
	select {
	case <-ch:
		break L
	case ch <- 1:
		continue L
	default:
		goto L
	}
M:
	for {
		select {
		case <-ch:
			break M
		default:
			continue M
		}
	}
}`,
	`func a(ch chan int) int {
	select {}
}

func b(ch chan int) int {
	select {
	case <-ch:
		return 1
	case ch <- 1:
		panic(0)
	}
}

func c(ch chan int) int {
	select {
	case <-ch:
		return 1
	default:
	}
}

func d(ch chan int) int {
	select {
	case <-ch:
		return 1
	default:
		break
	}
}

func e(ch chan int) int {
L:
	select {
	case <-ch:
		for {
			break L
		}
	}
}

func g(ch chan int) int {
	select {
	case <-ch:
		for {
			break
		}
		return 1
	case v := <-ch:
		if v > 0 {
			return 1
		} else {
			goto L
		}
	}
L:
	return 0
}

func h(ch chan int) int {
L:
	for {
		select {
		case <-ch:
			break L
		}
	}
}

func i(ch chan int) int {
	for {
		select {
		case <-ch:
			break
		}
	}
}

func j(ch chan int) int {
	select {
	case <-ch:
		return 1
	case x:
	}
}`,
	`func f(ch chan int, in <-chan string, out chan<- bool, n int) {
	select {
	case v := <-ch:
	case v, ok := <-in:
	case w := <-ch:
		w = 1
	case u, ok := <-ch:
		_ = u
	}
	select {
	case undefined <- 1:
	case ch <- undefined:
	case ch <- "s":
	case v := <-n:
		_ = v
	case v := <-out:
		_ = v
	case in <- "s":
	case out <- true:
	case <-in:
	case <-undefined:
	case n = <-in:
	case n, n = <-ch:
	case v, ok, z := <-ch:
	case nil <- 1:
	case <-nil:
	case a, b := <-ch, 1:
	}
}`,
	`func f(ch chan int) {
	select {
	case v := <-ch:
		var v string
		_ = v
	case v := <-ch:
		v := v
		_ = v
	case ch := <-ch:
		_ = ch + 1
	case ch <- <-ch:
		var ch int
		_ = ch
	case x, ch := <-ch:
		_, _ = x, !ch
	}
	select {
	case v := <-func() chan int {
		select {
		case w := <-ch:
			return nil
		}
	}():
	}
}`,
	`func f(ch chan int, x any) {
	goto L
	select {
	case <-ch:
	L:
	}
	goto M
	switch x.(type) {
	case int:
	M:
		goto M
	N:
	}
	select {
	case v := <-ch:
		goto O
		w := v
	O:
		_ = w
	P:
	}
	switch v := x.(type) {
	case int:
		goto Q
		var w = v
	Q:
		_ = w
	}
R:
	switch x.(type) {
	case int:
		for {
			break R
			continue R
		}
	}
S:
	for {
		switch x.(type) {
		case int:
			continue S
		default:
			select {
			default:
				break S
			}
		}
	}
}`,
	`var ch chan int

var a = func() int {
	select {
	case v := <-ch:
		return v + b
	}
}()

var b = <-ch

type T [len(func() [1]int {
	select {
	case <-ch:
	}
	return [1]int{}
}())]int

func f() (r int) {
	select {
	case r := <-ch:
		return
	case r = <-ch:
		return
	}
}`,
	`func f(ch chan int, x int) {
	_ = func() {
	L:
		goto L
	}
	select {
	case x:
	M:
		goto N
	}
}

func g(ch chan int, x int) {
	select {
	case x:
	M:
		goto N
	}
O:
}

func h() {
P:
}

func i(ch chan int, x int) {
	select {
	case x:
		goto Q
	}
	_ = func() {
		select {
		case x:
			goto R
		}
		goto S
	}
}`,
	`type A = undefined

type B = A

func f(x any, y interface{ m() }) {
	switch x.(type) {
	case A, A:
	case B:
	case *A, *A:
	}
	switch v := y.(type) {
	case A:
		_ = v
	case B, int:
		_ = v
	}
}`,
	`func a(ch chan int, x any) int {
	select {
	case <-ch:
		if x == nil {
			break
		}
		return 1
	}
}

func b(ch chan int, x any) int {
	switch x.(type) {
	default:
		if x == nil {
			break
		}
		return 1
	}
}

func c(ch chan int, x any) int {
L:
	select {
	case <-ch:
		for {
			select {
			default:
				break
			case <-ch:
				break L
			}
		}
	}
}

func d(ch chan int, x any) int {
	select {
	case <-ch:
		for {
			switch x.(type) {
			case int:
				break
			}
			select {
			default:
				break
			}
		}
	}
}`,
	`func f(x any, ch chan int) {
	switch {
	case true:
		switch x.(type) {
		case int:
			fallthrough
		}
	case false:
		select {
		case <-ch:
			fallthrough
		}
	default:
		switch x.(type) {
		default:
			fallthrough
		}
	}
	switch {
	default:
		select {
		default:
			fallthrough
		}
	}
}`,
}
