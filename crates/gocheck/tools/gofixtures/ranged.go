package main

// ranged are declarations of one file of package p with range
// statements: over slices, arrays, pointers to arrays, maps, channels,
// strings, integers and functions, and over what nothing ranges over,
// with no variable, one, two and one too many, declared or assigned,
// used, unused or declared twice, and what is no variable.
var ranged = []string{
	`type T struct{}

func f(s []int, a [3]string, p *[2]bool, m map[string]float64, ch chan int, rc <-chan T, str string) {
	for range s {
	}
	for i := range s {
		_ = i
	}
	for i, v := range s {
		_, _ = i, v
	}
	for i, v := range a {
		_, _ = i, v
	}
	for i, v := range p {
		_, _ = i, v
	}
	for k, v := range m {
		_, _ = k, v
	}
	for v := range ch {
		_ = v
	}
	for v := range rc {
		_ = v
	}
	for i, c := range str {
		_, _ = i, c
	}
	for i, c := range "abc" {
		_, _ = i, c
	}
	for i := range 10 {
		_ = i
	}
	for range 10 {
	}
	for range 'a' {
	}
}`,
	`func f(s []int, m map[string]bool, ch chan int, str string) {
	for i, v := range s {
	}
	for k, v := range m {
	}
	for v := range ch {
	}
	for i := range 3 {
	}
	for _, c := range str {
	}
	for i := range s {
		i := i
	}
}`,
	`func f(ch chan int, rc <-chan int, n int, it func(func() bool), one func(func(int) bool)) {
	for a, b := range ch {
		_, _ = a, b
	}
	for a, b := range rc {
	}
	for i, v := range n {
		_, _ = i, v
	}
	for i, v := range 10 {
	}
	for k := range it {
		_ = k
	}
	for k, v := range it {
		_, _ = k, v
	}
	for k, v := range one {
		_, _ = k, v
	}
	var a, b int
	for a, b = range ch {
	}
	for a, b = range n {
	}
	for a = range it {
	}
	for a, b = range one {
	}
	for a, undefined = range ch {
	}
	for undefined = range it {
	}
}`,
	`type T struct{ n int }

type I interface{ m() }

func f(x float64, t T, i I, e any, pp **[2]int, ps *[]int, b bool, c complex128, pt *T, fn func()) {
	for range x {
	}
	for range t {
	}
	for range i {
	}
	for range e {
	}
	for range pp {
	}
	for range ps {
	}
	for range b {
	}
	for range c {
	}
	for range pt {
	}
	for range nil {
	}
	for range 1.5 {
	}
	for range 1.0 {
	}
	for range true {
	}
	for range 1i {
	}
	for range T {
	}
	for range int {
	}
	for range len {
	}
	for range undefined {
	}
	for range fn() {
	}
	for range T{} {
	}
	for i, v := range x {
		_, _ = i, v
	}
	for i, v := range undefined {
	}
	var j, w int
	for j, w = range x {
	}
	for j, w = range undefined {
	}
}`,
	`type S chan<- int

type A = chan<- string

func f(sc chan<- int, s S, a A, ps *S) {
	for range sc {
	}
	for v := range sc {
		_ = v
	}
	for range s {
	}
	for v := range s {
	}
	for range a {
	}
	for range ps {
	}
	for range make(chan<- T) {
	}
	for range (chan<- int)(nil) {
	}
	var v int
	for v = range sc {
	}
}`,
	`func f(s []int, m map[string]bool, str string, a [2]float64, ch chan string) {
	var i, v int
	var k string
	var ok bool
	var r rune
	var x float64
	for i = range s {
	}
	for i, v = range s {
	}
	for k, ok = range m {
	}
	for i, r = range str {
	}
	for i, x = range a {
	}
	for k = range ch {
	}
	for _ = range s {
	}
	for _, _ = range s {
	}
	for _, v = range s {
	}
	for i, _ = range s {
	}
	for (i), (v) = range s {
	}
}`,
	`type T struct{ n int }

func f(s []int, m map[string]bool, t T, p *int, e []any, q map[int]int) {
	for t.n = range s {
	}
	for *p = range s {
	}
	for q[0] = range s {
	}
	for s[0], s[1] = range s {
	}
	for e[0], e[1] = range m {
	}
	for t.n, *p = range q {
	}
	for q[1], q[2] = range q {
	}
	var a any
	for a = range m {
	}
	for a, a = range m {
	}
}`,
	`type T struct{ n int }

func g() int

func f(s []int, m map[string]bool, str string, t T) {
	var k string
	var n int
	var b bool
	for k = range s {
	}
	for n, k = range s {
	}
	for n = range m {
	}
	for k, n = range m {
	}
	for b, b = range str {
	}
	for n, n = range str {
	}
	for 1 = range s {
	}
	for g() = range s {
	}
	for n, g() = range s {
	}
	for nil = range s {
	}
	for t = range s {
	}
	for T = range s {
	}
	for f = range s {
	}
	for len = range s {
	}
	for undefined = range s {
	}
	for n, undefined = range s {
	}
	for t.x, t.n = range s {
	}
	for "a", 1.5 = range s {
	}
}`,
	`type N int

type U8 = uint8

const c8 int8 = 5

const big = 1 << 100

func f(n int, i8 int8, u uint, x N, a U8, p uintptr, r rune, b byte, s uint) {
	for i := range n {
		_ = i
	}
	for i := range i8 {
		_ = i
	}
	for i := range u {
		_ = i
	}
	for i := range x {
		_ = i
	}
	for i := range a {
		_ = i
	}
	for i := range p {
		_ = i
	}
	for i := range r {
		_ = i
	}
	for i := range b {
		_ = i
	}
	for i := range c8 {
		_ = i
	}
	for i := range 10 {
		_ = i
	}
	for i := range 'a' {
		_ = i
	}
	for i := range -1 {
		_ = i
	}
	for i := range 0 {
		_ = i
	}
	for i := range big {
		_ = i
	}
	for i := range 1 << s {
		_ = i
	}
	for i := range len("abc") {
		_ = i
	}
	for i := range N(3) {
		_ = i
	}
	for i := range n + 1 {
		_ = i
	}
	for i := range 'a' + 1 {
		_ = i
	}
	for i := range 6 / 4.0 * 2 {
		_ = i
	}
}`,
	`const big = 1 << 100

func f(n int, s uint) {
	for range n {
	}
	for range 10 {
	}
	for range 'a' {
	}
	for range big {
	}
	for range -big {
	}
	for range 1 << s {
	}
	for range 1 << 62 {
	}
	for range 1 << 63 {
	}
	for range 2.0 {
	}
	for range 4 / 2.0 {
	}
	for range "a" + "b" {
	}
	for range n == 1 {
	}
	for _ = range 10 {
	}
	for _ = range big {
	}
	for _ = range 'a' {
	}
	for _ := range 10 {
	}
	for _ := range big {
	}
}`,
	`type N int

func f(n int, n8 int8) {
	var i int
	var i8 int8
	var u uint
	var x N
	var fl float64
	var str string
	var a any
	var c complex128
	var p *int
	for i = range n {
	}
	for i = range 10 {
	}
	for i8 = range 10 {
	}
	for i8 = range 1000 {
	}
	for u = range 10 {
	}
	for u = range -1 {
	}
	for x = range 10 {
	}
	for x = range n {
	}
	for i = range n8 {
	}
	for i8 = range n8 {
	}
	for fl = range 10 {
	}
	for fl = range n {
	}
	for c = range 10 {
	}
	for str = range 10 {
	}
	for a = range 10 {
	}
	for a = range n {
	}
	for a = range 'a' {
	}
	for p = range 10 {
	}
	for *p = range 10 {
	}
	for i = range 'a' {
	}
	for i = range 1 << 100 {
	}
	for undefined = range 10 {
	}
	for 1 = range 10 {
	}
	for fl, i = range 10 {
	}
	for i, fl = range 10 {
	}
}`,
	`type B bool

type Y func(int) bool

type Seq func(yield func(int) bool)

type Seq2 func(yield func(string, T) bool)

type T struct{}

func (T) All(yield func(int) bool) {}

func (*T) Keys(yield func(k, v string) bool) {}

func it(yield func(int) bool)

func f(t T, s Seq, s2 Seq2, none func(func() bool), y func(Y), named func(yield Y)) {
	for range it {
	}
	for v := range it {
		_ = v
	}
	for v := range s {
		_ = v
	}
	for k, v := range s2 {
		_, _ = k, v
	}
	for range none {
	}
	for v := range y {
		_ = v
	}
	for v := range named {
		_ = v
	}
	for v := range t.All {
		_ = v
	}
	for k, v := range t.Keys {
		_, _ = k, v
	}
	for k := range t.Keys {
		_ = k
	}
	for v := range T.All {
		_ = v
	}
	for v := range (*T).Keys {
		_ = v
	}
	for v := range func(yield func(float64) bool) {} {
		_ = v
	}
	for v := range Seq(nil) {
		_ = v
	}
	for range it(nil) {
	}
	var i int
	var str string
	for i = range it {
	}
	for str = range it {
	}
	for str, str = range t.Keys {
	}
	for i, str = range t.Keys {
	}
}`,
	`type B bool

type E = bool

type V func(...int) bool

func f(
	a func(), b func(int), c func(func(int) bool, int), d func(func(int) bool) int, e func(yield func(int)),
	g func(yield func(int) int), h func(yield func(int) B), i func(yield func(int) (bool, error)),
	j func(yield func(a, b, c int) bool), k func(yield func(...int) bool), l func(yield func(int, ...string) bool),
	m func(yield V), n func(yield func(int) E), o func(yield ...func(int) bool), p func(yield *func() bool),
	q func(yield func(int) undefined), r func(yield undefined), s func(yield func(undefined, int) bool),
	t func(yield func(x, y, z int) int), u func(yield func(...int) B), v func() int, w func(yield any),
) {
	for range a {
	}
	for range b {
	}
	for range c {
	}
	for range d {
	}
	for range e {
	}
	for range g {
	}
	for range h {
	}
	for range i {
	}
	for range j {
	}
	for range k {
	}
	for range l {
	}
	for range m {
	}
	for x := range n {
		_ = x
	}
	for range o {
	}
	for range p {
	}
	for x := range q {
	}
	for range r {
	}
	for x, y := range s {
	}
	for range t {
	}
	for range u {
	}
	for range v {
	}
	for range w {
	}
	for x, y := range a {
	}
	for x := range k {
	}
}`,
	`func f(s []int, m map[string]bool) {
	for i := range i {
	}
	i := []string{}
	for i := range i {
		_ = i
	}
	for i, i := range s {
	}
	for v, v := range m {
		_ = v
	}
	for s := range s {
		_ = s
	}
	for m, s := range m {
		_, _ = m, s
	}
	for k, v := range m {
		k, v := v, k
		_, _ = k, v
	}
	for k := range m {
		var k int
		_ = k
	}
	for x := range x {
		_ = x
	}
	for a, b := range b {
		_ = a
	}
	_ = k
}`,
	`type T struct{ n int }

func f(s []int, t T, p *int, m map[string]bool) {
	for s[0] := range s {
	}
	for t.n := range s {
	}
	for *p := range s {
	}
	for s[0], v := range s {
		_ = v
	}
	for i, t.n := range s {
		_ = i
	}
	for t.n, *p := range s {
	}
	for (i) := range s {
	}
	for _ := range s {
	}
	for _, _ := range s {
	}
	for _, v := range s {
		_ = v
	}
	for i, _ := range s {
		_ = i
	}
	for 1 := range s {
	}
	for undefined.x, y := range m {
	}
	for s[0] := range 10 {
	}
	for s[0] := range 1 << 100 {
	}
	for t.n := range undefined {
	}
	for f() := range m {
	}
}`,
	`func f(s []int) int {
	for range s {
		break
	}
	for range s {
		continue
	}
	for range s {
		switch {
		case true:
			break
		default:
			continue
		}
		select {
		default:
			continue
		}
		func() {
			break
		}()
		func() {
			continue
		}()
	}
	for range s {
		fallthrough
	}
	switch {
	case true:
		for range s {
			fallthrough
		}
	default:
	}
	for range s {
		return 1
	}
}`,
	`func f(s []int, m map[int]int) int {
L:
	for i := range s {
		for j := range m {
			if i == j {
				continue L
			}
			break L
		}
		goto L
	}
M:
	for range s {
		for range m {
			continue N
		}
	}
N:
	_ = 1
	goto P
	for range s {
	P:
	}
	for {
		for range s {
			break
		}
	}
}

func g(s []int) int {
	for range s {
	}
}

func h(s []int) int {
L:
	for {
		for range s {
			break L
		}
	}
}

func i(s []int) int {
	for {
		for range s {
			break
		}
	}
}

func j(s []int) int {
L:
	for range s {
		for {
			break L
		}
	}
}`,
	`type A = undefined

type I = A

func f(s []A, m map[undefined]int, n map[int]A, t []undefined, u map[A]I, ch chan A, a [2]undefined, p *[2]A) {
	for _, v := range s {
	}
	for i, v := range s {
	}
	for k, v := range m {
	}
	for k, v := range n {
	}
	for i, v := range t {
	}
	for k, v := range u {
	}
	for v := range ch {
	}
	for i, v := range a {
	}
	for i, v := range p {
	}
	var x int
	for x, x = range m {
	}
	for x, x = range s {
	}
	for x, x = range u {
	}
}`,
	`func two() (int, int)

func none()

func f(ch chan []int, g func() []int, m map[string][]int, p *[]int, pa *[2]int) {
	for range <-ch {
	}
	for i := range <-ch {
		_ = i
	}
	for i, v := range g() {
		_, _ = i, v
	}
	for range two() {
	}
	for i := range two() {
	}
	for range none() {
	}
	for i := range m["a"] {
		_ = i
	}
	for i := range *p {
		_ = i
	}
	for i := range *pa {
		_ = i
	}
	for i := range &[2]int{} {
		_ = i
	}
	for i := range [...]string{"a", "b"} {
		_ = i
	}
	for i, v := range func() []int { return nil }() {
		_, _ = i, v
	}
	for i := range func() []int { x := 1; return nil }() {
	}
	for i, v := range []struct{ n int }{{1}} {
		_, _ = i, v.n
	}
	for i := range (g()) {
		_ = i
	}
}`,
	`type S []int

type M map[string]S

type P *[3]int

type Arr [3]int

type C chan int

type R <-chan C

type Str string

type AS = S

type PS *S

func f(s S, m M, p P, pa *Arr, c C, r R, str Str, as AS, ps PS, a Arr, pp *P) {
	for i, v := range s {
		_, _ = i, v
	}
	for k, v := range m {
		_, _ = k, v
	}
	for i, v := range p {
		_, _ = i, v
	}
	for i, v := range pa {
		_, _ = i, v
	}
	for v := range c {
		_ = v
	}
	for v := range r {
		_ = v
	}
	for i, c := range str {
		_, _ = i, c
	}
	for i, v := range as {
		_, _ = i, v
	}
	for range ps {
	}
	for i, v := range a {
		_, _ = i, v
	}
	for range pp {
	}
	for i, c := range Str("a") {
		_, _ = i, c
	}
	for i, v := range S{1} {
		_, _ = i, v
	}
	for i, v := range &Arr{} {
		_, _ = i, v
	}
}`,
	`const s = "abc"

const n = 3

const r = 'x'

type Str string

const t Str = "t"

var v = func() int {
	for i := range n {
		return i
	}
	for i, c := range s {
		return i + int(c)
	}
	for range r {
	}
	for i, c := range t {
		_, _ = i, c
	}
	return 0
}()

var w = func() (out []int) {
	for i := range v {
		out = append(out, i)
	}
	return
}

var x = [...]int{1, 2, len(w())}

func init() {
	for i, e := range x {
		x[i] = e + v
	}
}`,
	`func f(s []int, m map[string]int) {
	var i int
	for i = range s {
	}
	var j, k int
	for j, k = range s {
	}
	var unused string
	for unused = range m {
	}
	var used string
	for used = range m {
		_ = used
	}
	for a, b := range m {
		for b, a := range m {
			_ = a
		}
		_ = b
	}
	for outer := range s {
		func() {
			for inner := range outer {
				_ = inner + outer
			}
		}()
	}
	for q := range s {
		q++
	}
	for q := range s {
		q = 1
	}
	for _, q := range s {
		_ = func() int { return q }
	}
}`,
	`func f(s []int, m map[string]int, ch chan int) {
	for i, v := range s {
		s[i] = v
		s = append(s, i)
		for k := range m {
			delete(m, k)
		}
		ch <- v
	}
	for v := range ch {
		if v > 0 {
			continue
		}
		go func() { ch <- v }()
		defer func() { _ = v }()
	}
	for i := range len(s) {
		for j := range i {
			_ = s[j]
		}
	}
	for i, c := range "héllo" {
		_ = string(c)
		_ = i
		var r rune = c
		var b int32 = c
		_, _ = r, b
	}
	var x struct{ a, b int }
	for x.a, x.b = range s {
	}
	type T []T
	for i, t := range T{} {
		for j, u := range t {
			_, _, _ = i, j, u
		}
	}
}`,
	`func f(s []int) {
	for i := range s {
		_ = i
	}
	_ = i
	for range s {
		x := 1
	}
	for a, b := range s
	{
	}
	for a, b, c := range s {
	}
	for a, b, c = range s {
	}
	for a := range {
	}
	for range {
	}
	for a = range s, s {
	}
	for := range s {
	}
	for i := 0; range s; {
	}
	for i += range s {
	}
}`,
	`type T struct{}

func (T) m() {
	for i, v := range []T{} {
		v.m()
		_ = i
	}
}

func f(any) {
	var a any
	for a = range []int{} {
	}
	var e error
	for e = range []error{} {
	}
	for e = range []any{} {
	}
	for _, e = range []int{} {
	}
	for a, e = range map[error]error{} {
	}
	var i interface{ m() }
	for _, i = range []T{} {
	}
	for _, i = range []*T{} {
	}
	for i = range make(chan int) {
	}
	var fn func()
	for fn = range make(chan func()) {
	}
	for fn = range make(chan func(int)) {
	}
	for _, fn = range []func(){func() {}} {
	}
	var up *int
	for _, up = range []*int{nil} {
	}
	for _, up = range []*string{} {
	}
}`,
}

// rangedPackages are packages of files that ask for a version of
// their own, around the ones a range over an integer and over a
// function need.
var rangedPackages = [][]string{
	{"//go:build go1.21\n\npackage p\n\n" + rangedOld, "//go:build go1.22\n\npackage p\n\n" + rangedNew("g", "j"),
		"//go:build go1.23\n\npackage p\n\n" + rangedNew("h", "k"), "package p\n\n" + rangedNew("i", "l")},
	{"//go:build go1.22\n\npackage p\n\n" + rangedOld},
	{"//go:build go1.23\n\npackage p\n\n" + rangedOld},
	{"//go:build go1.21\n\npackage p\n\nfunc f() {\n\tfor range 1 << 100 {\n\t}\n\tfor _ = range 1 << 100 {\n\t}\n\tvar i int8\n\tfor i = range 1000 {\n\t}\n\tfor j := range 1 << 100 {\n\t}\n\tvar unused int\n\tfor unused = range 3 {\n\t}\n\tfor undefined = range 3 {\n\t}\n\tfor s := range \"a\" {\n\t}\n}\n"},
}

// rangedOld is a file that ranges over integers and functions in
// every way.
const rangedOld = `func f(n int, it func(func(int) bool), bad func(func(int) int), s []int) {
	for range n {
	}
	for range 10 {
	}
	for i := range n {
		_ = i
	}
	for i := range 10 {
	}
	for i, v := range 10 {
	}
	var j int
	var x float64
	for j = range n {
	}
	for x = range 10 {
	}
	for j, x = range 10 {
	}
	for range it {
	}
	for v := range it {
		_ = v
	}
	for v := range it {
	}
	for j = range it {
	}
	for x = range it {
	}
	for k, v := range it {
	}
	for range bad {
	}
	for range s {
	}
	for i, v := range s {
		_, _ = i, v
	}
}
`

// rangedNew is the same file with other names for what it declares.
func rangedNew(f, it string) string {
	return "func " + f + "(n int, " + it + " func(func(int) bool)) {\n\tfor i := range n {\n\t\t_ = i\n\t}\n\tfor range 3 {\n\t}\n\tfor v := range " + it +
		" {\n\t\t_ = v\n\t}\n\tvar x float64\n\tfor x = range 3 {\n\t}\n}\n"
}
