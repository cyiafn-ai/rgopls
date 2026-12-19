//! The files of the folder `defs` of a recorded session, in which an
//! editor asks for definitions: what `dump/defined.go` of the recorder
//! holds, byte for byte. Every seed of `defined.tsv` reads them, so a
//! byte that differs shows there.

use super::places::Furnished;

/// A package to find definitions in: imports with and without a
/// name, embedded fields, labels and branches, a type switch, the
/// built-ins, package unsafe and a function in assembly.
const D: &[u8] = b"package def\n\
      \n\
      import (\n\
      \t\"unsafe\"\n\
      \n\
      \tlib \"example.com/defs/lib\"\n\
      \ttwo \"example.com/defs/lib\"\n\
      )\n\
      \n\
      // T embeds.\n\
      type T struct {\n\
      \tlib.Named\n\
      \t*E\n\
      \tN, M int\n\
      \tf    func(int) error\n\
      }\n\
      \n\
      // E is embedded.\n\
      type E struct{ X int }\n\
      \n\
      type (\n\
      \tAlias = T\n\
      \tNum   int\n\
      )\n\
      \n\
      // Method is a method.\n\
      func (t *T) Method(n int) (res int, err error) {\n\
      \tif n > 0 {\n\
      \t\treturn t.N + n, nil\n\
      \t}\n\
      \treturn\n\
      }\n\
      \n\
      func sum(xs ...int) (total int) {\n\
      \tfor i, x := range xs {\n\
      \t\tif x < 0 {\n\
      \t\t\tcontinue\n\
      \t\t}\n\
      \t\tif i > 10 {\n\
      \t\t\tbreak\n\
      \t\t}\n\
      \t\ttotal += x\n\
      \t}\n\
      \treturn total\n\
      }\n\
      \n\
      func flow(n int, v any) string {\n\
      outer:\n\
      \tfor {\n\
      \t\tswitch n {\n\
      \t\tcase 1:\n\
      \t\t\tbreak\n\
      \t\tcase 2:\n\
      \t\t\tbreak outer\n\
      \t\tcase 3:\n\
      \t\t\tcontinue outer\n\
      \t\tdefault:\n\
      \t\t\tgoto done\n\
      \t\t}\n\
      \t\tselect {\n\
      \t\tdefault:\n\
      \t\t\tbreak\n\
      \t\t}\n\
      \t}\n\
      done:\n\
      \tswitch x := v.(type) {\n\
      \tcase int, string:\n\
      \t\t_ = x\n\
      \t\tbreak\n\
      \tcase T:\n\
      \t\treturn x.Name + x.Hello()\n\
      \tcase nil:\n\
      \t}\n\
      \tf := func() int {\n\
      \t\treturn len(\"x\")\n\
      \t}\n\
      \tgoto missing\n\
      \treturn two.New(\"a\").Hello() + string(rune(f())) + lib.Named{Name: \"b\"}.Name\n\
      }\n\
      \n\
      func bare() {\n\
      \treturn\n\
      \tbreak\n\
      \tcontinue lost\n\
      }\n\
      \n\
      var (\n\
      \tp    = unsafe.Pointer(nil)\n\
      \tsize = unsafe.Sizeof(Num(0))\n\
      \te    error\n\
      \tmsg  = e.Error()\n\
      \tok   = true && false\n\
      \tc    = cap(make([]int, 0, iota))\n\
      \tt    = T{N: 1, E: &E{X: 2}}\n\
      \tu    = t.X + t.E.X + t.N + int(Pi) + undefined + inE\n\
      \tlit  = &Alias{}\n\
      \tptr  *T\n\
      \tfn   = (*T).Method\n\
      \tl    = lib.Count + two.Other\n\
      )\n\
      \n\
      // Pi is about three.\n\
      const Pi = 3.14\n\
      \n\
      // asm is in assembly.\n\
      func asm(x int) int\n\
      \n\
      func noasm()\n";

/// The second file of the package, with the package comment.
const E: &[u8] = b"// Package def is documented in this file.\n\
      package def\n\
      \n\
      var inE = len(msg) + int(size)\n";

/// Its test file, which the `go` command lists in some sessions.
const TEST: &[u8] = b"package def\n\
      \n\
      func TestSum() int { return sum(1, 2) + testOnly }\n\
      \n\
      var testOnly = inE\n";

/// Its assembly file.
const ASM: &[u8] = b"#include \"textflag.h\"\n\
      \n\
      // \xc3\xa9 TEXT 1\xc2\xb7asm<A>(SB) and \xc2\xb7asm(SB)\n\
      TEXT \xc2\xb7asm(SB), NOSPLIT, $0-16\n\
      \tRET\n";

/// The library it imports.
const LIB: &[u8] = b"// Package lib is a library.\n\
      package lib\n\
      \n\
      // Named has a name.\n\
      type Named struct{ Name string }\n\
      \n\
      // Hello greets.\n\
      func (n Named) Hello() string { return \"hello \" + n.Name }\n\
      \n\
      // Count counts.\n\
      var Count, \xc3\xa9, /*\xf0\x9f\x98\x80*/ Other = 1, \"\", 2\n\
      \n\
      // New makes one.\n\
      func New(name string) *Named { return &Named{Name: name} }\n";

/// A package nothing imports.
const IN: &[u8] = b"package in\n\
      \n\
      // V is a value.\n\
      var V = 1\n";

/// What stands in for Go's `builtin.go`.
const BUILTIN: &[u8] = b"// Package builtin stands in for Go's.\n\
      package builtin\n\
      \n\
      type Type int\n\
      \n\
      type int int\n\
      \n\
      type string string\n\
      \n\
      type error interface {\n\
      \tError() string\n\
      }\n\
      \n\
      const (\n\
      \ttrue  = 0 == 0\n\
      \tfalse = 0 != 0\n\
      )\n\
      \n\
      const iota = 0\n\
      \n\
      var nil Type\n\
      \n\
      func len(v Type) int\n\
      \n\
      func cap(v Type) int\n\
      \n\
      func make(t Type, size ...int) Type\n\
      \n\
      type any = interface{}\n";

/// What stands in for Go's `unsafe.go`.
const UNSAFE: &[u8] = b"package unsafe\n\
      \n\
      type ArbitraryType int\n\
      \n\
      type Pointer *ArbitraryType\n\
      \n\
      func Sizeof(x ArbitraryType) uintptr\n";

/// A second file of the library, which the `go` command lists in one
/// session.
const LIB_MORE: &[u8] = b"// Package lib has two files.\n\
      package lib\n\
      \n\
      import ()\n\
      \n\
      // M is more.\n\
      var M = 1\n";

/// A second assembly file, listed in the same session.
const ASM_MORE: &[u8] = b"TEXT \xc2\xb7asm(SB), $0\n\
      \tRET\n\
      \n\
      TEXT \xc2\xb7noasm(SB), $0 // TEXT\n\
      \tRET\n";

/// A stand-in for Go's package `bytes`, listed in sessions about inlay
/// hints.
const STD_BYTES: &[u8] = b"package bytes\n\
      \n\
      type Buffer struct{ b []byte }\n\
      \n\
      func (b *Buffer) WriteString(s string) (int, error) { return 0, nil }\n\
      \n\
      func (b *Buffer) Write(p []byte) (int, error) { return 0, nil }\n\
      \n\
      func (b *Buffer) Read(p []byte) (int, error) { return 0, nil }\n";

/// A stand-in for Go's package `fmt`, listed in sessions about inlay
/// hints.
const STD_FMT: &[u8] = b"package fmt\n\
      \n\
      func Println(a ...any) (n int, err error) { return 0, nil }\n\
      \n\
      func Errorf(format string, a ...any) error { return nil }\n\
      \n\
      func Fprintln(w any, a ...any) (n int, err error) { return 0, nil }\n";

/// A stand-in for Go's package `hash/maphash`, listed in sessions about inlay
/// hints.
const STD_MAPHASH: &[u8] = b"package maphash\n\
      \n\
      type Hash struct{ n int }\n\
      \n\
      func (h *Hash) Write(b []byte) (int, error) { return 0, nil }\n";

/// A stand-in for Go's package `io`, listed in sessions about inlay
/// hints.
const STD_IO: &[u8] = b"package io\n\
      \n\
      type Writer interface{ Write(p []byte) (int, error) }\n\
      \n\
      type Reader interface{ Read(p []byte) (int, error) }\n\
      \n\
      func WriteString(w Writer, s string) (int, error) { return 0, nil }\n\
      \n\
      func ReadAll(r Reader) ([]byte, error) { return nil, nil }\n";

/// A stand-in for Go's package `strings`, listed in sessions about inlay
/// hints.
const STD_STRINGS: &[u8] = b"package strings\n\
      \n\
      type Builder struct{ b []byte }\n\
      \n\
      func (b *Builder) Write(p []byte) (int, error) { return 0, nil }\n\
      \n\
      func (b *Builder) Reset() {}\n\
      \n\
      func Of[T any](t T, n int) []T { return nil }\n";

/// The files, each with its text.
pub(super) const FILES: [Furnished; 17] = [
    ("defs/go.mod", b"module example.com/defs\n\ngo 1.27\n"),
    ("defs/d.go", D),
    ("defs/e.go", E),
    ("defs/d_test.go", TEST),
    ("defs/a.s", ASM),
    ("defs/lib/l.go", LIB),
    ("defs/in/in.go", IN),
    ("defs/f.txt", b"text\n"),
    ("defs/builtin/builtin.go", BUILTIN),
    ("defs/unsafe/unsafe.go", UNSAFE),
    ("defs/lib/m.go", LIB_MORE),
    ("defs/b.s", ASM_MORE),
    ("defs/std/bytes/s.go", STD_BYTES),
    ("defs/std/fmt/s.go", STD_FMT),
    ("defs/std/hash/maphash/s.go", STD_MAPHASH),
    ("defs/std/io/s.go", STD_IO),
    ("defs/std/strings/s.go", STD_STRINGS),
];
