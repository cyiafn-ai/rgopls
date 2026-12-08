package main

import (
	"fmt"
	"go/types"
	"slices"
	"strings"
)

// writtenPairs are programs written by hand that leave two types to
// compare, and programs for type sets and predicates.
var writtenPairs = []string{
	// The same and not the same.
	"basic:2 basic:2", "basic:8 univ:byte", "basic:5 univ:rune", "basic:2 basic:3", "basic:2 slice basic:2 slice",
	"basic:2 array:3 basic:2 array:3", "basic:2 array:3 basic:2 array:4", "basic:2 array:-1 basic:2 array:4",
	"basic:2 array:3 basic:2 array:-1", "basic:2 array:3 basic:17 array:3", "basic:2 slice basic:2 pointer",
	"basic:2 basic:17 map basic:2 basic:17 map", "basic:2 basic:17 map basic:17 basic:17 map",
	"basic:2 basic:17 map basic:2 basic:2 map", "basic:2 chan:0 basic:2 chan:0", "basic:2 chan:0 basic:2 chan:1",
	"basic:2 chan:1 basic:17 chan:1", "niltype niltype", "basic:2 niltype", "niltype basic:2",
	"basic:20 basic:22", "basic:22 basic:20", "basic:21 basic:23", "basic:20 basic:20", "basic:19 basic:20",
	"basic:20 basic:24", "basic:25 basic:20", "basic:2 basic:20",
	// Structs: names, packages, embedding and tags.
	"basic:2 field:1:A:0 struct:1 basic:2 field:2:A:0 struct:1",
	"basic:2 field:1:a:0 struct:1 basic:2 field:2:a:0 struct:1",
	"basic:2 field:1:a:0 struct:1 basic:2 field:1:a:0 struct:1",
	"basic:2 field:0:a:0 struct:1 basic:2 field:3:a:0 struct:1",
	"basic:2 field:0:a:0 struct:1 basic:2 field:0:a:0 struct:1",
	"basic:2 field:1:a:0 struct:1 basic:2 field:1:b:0 struct:1",
	"basic:2 field:1:int:0 struct:1 basic:2 field:1:int:1 struct:1",
	"basic:2 field:1:A:0 struct:1:x basic:2 field:1:A:0 struct:1:y",
	"basic:2 field:1:A:0 struct:1:x basic:2 field:1:A:0 struct:1",
	"basic:2 field:1:A:0 struct:1:x basic:2 field:1:A:0 struct:1:x",
	"basic:2 field:1:A:0 basic:2 field:1:B:0 struct:2::y basic:2 field:1:A:0 basic:2 field:1:B:0 struct:2:x:y",
	"basic:2 field:1:A:0 struct:1 basic:2 field:1:A:0 basic:2 field:1:B:0 struct:2",
	"basic:2 field:1:A:0 struct:1 basic:17 field:1:A:0 struct:1", "struct:0 struct:0",
	// Tuples and function types.
	"basic:2 param:1:a tuple:1 basic:2 param:1:b tuple:1", "basic:2 param:1:a tuple:1 basic:17 param:1:a tuple:1",
	"basic:2 param:1:a tuple:1 basic:2 param:1:a basic:2 param:1:b tuple:2",
	"sig:0:0:0:0:0:0 sig:0:0:0:0:0:0", "basic:2 param:1:a sig:1:0:0:0:0:0 basic:2 param:1:b sig:1:0:0:0:0:0",
	"basic:2 param:1:a sig:1:0:0:0:0:0 basic:2 param:1:a sig:0:1:0:0:0:0",
	"basic:2 slice param:1:a sig:1:0:1:0:0:0 basic:2 slice param:1:a sig:1:0:0:0:0:0",
	"basic:2 param:1:a sig:1:0:0:0:0:0 sig:0:0:0:0:0:0", "sig:0:0:0:0:0:0 basic:2 param:1:a sig:0:1:0:0:0:0",
	"basic:2 var:1:r sig:0:0:0:1:0:0 basic:17 var:1:r sig:0:0:0:1:0:0",
	// Defined types, aliases and type parameters.
	"tname:1:T basic:2 named dup", "tname:1:T basic:2 named tname:1:T basic:2 named",
	"tname:1:T dup basic:2 named swap basic:17 named", "tname:1:T basic:2 named dup alias:1:A",
	"basic:2 alias:1:A basic:2 alias:2:B", "basic:2 alias:1:A alias:1:B basic:2", "tname:1:T niltype named basic:2",
	"univ:any tparam:1:P dup", "univ:any tparam:1:P univ:any tparam:1:P", "univ:any tparam:1:P dup alias:1:A",
	"univ:any tparam:1:P univ:any", "univ:any iface:0:0", "univ:error univ:error under",
	// Generic function types: the names of type parameters do not count.
	"univ:any tparam:1:P dup param:1:a sig:1:0:0:0:0:1 univ:any tparam:1:Q dup param:1:a sig:1:0:0:0:0:1",
	"univ:any tparam:1:P dup param:1:a sig:1:0:0:0:0:1 univ:comparable tparam:1:Q dup param:1:a sig:1:0:0:0:0:1",
	"univ:any tparam:1:P dup param:1:a sig:1:0:0:0:0:1 univ:any tparam:1:Q dup slice param:1:a sig:1:0:0:0:0:1",
	"univ:any tparam:1:P dup param:1:a sig:1:0:0:0:0:1 basic:2 param:1:a sig:1:0:0:0:0:0",
	"univ:any tparam:1:P sig:0:0:0:0:0:1 univ:any tparam:1:P univ:any tparam:1:Q sig:0:0:0:0:0:2",
	"univ:any tparam:1:P univ:any tparam:1:Q pick:1 param:1:a sig:1:0:0:0:0:2 " +
		"univ:any tparam:1:P univ:any tparam:1:Q pick:0 param:1:a sig:1:0:0:0:0:2",
	"univ:any tparam:1:P univ:any tparam:1:Q pick:1 param:1:a pick:1 param:1:b sig:2:0:0:0:0:2 " +
		"univ:any tparam:1:X univ:any tparam:1:Y pick:1 param:1:a pick:1 param:1:b sig:2:0:0:0:0:2",
	// A constraint over another type parameter, as [S ~[]E, E any].
	"univ:any tparam:1:E dup slice union:1:1 tparam:1:S swap pick:1 param:1:s sig:1:0:0:0:0:2 " +
		"univ:any tparam:1:F dup slice union:1:1 tparam:1:T swap pick:1 param:1:s sig:1:0:0:0:0:2",
	"univ:any tparam:1:E dup slice union:1:1 tparam:1:S swap pick:1 param:1:s sig:1:0:0:0:0:2 " +
		"univ:any tparam:1:F dup pointer union:1:1 tparam:1:T swap pick:1 param:1:s sig:1:0:0:0:0:2",
	"univ:any tparam:1:E dup slice union:1:1 tparam:1:S swap pick:1 param:1:s sig:1:0:0:0:0:2 " +
		"univ:any tparam:1:F dup slice union:1:0 tparam:1:T swap pick:1 param:1:s sig:1:0:0:0:0:2",
	"univ:any tparam:1:E dup slice union:1:1 iface:0:1 tparam:1:S sig:0:0:0:0:0:2 " +
		"univ:any tparam:1:F dup slice union:1:1 iface:0:1 tparam:1:T sig:0:0:0:0:0:2",
	// A constraint with a method over its own type parameter.
	"niltype tparam:1:P dup dup param:1:x sig:1:0:0:0:0:0 func:1:m iface:1:0 setconstraint sig:0:0:0:0:0:1 " +
		"niltype tparam:1:Q dup dup param:1:x sig:1:0:0:0:0:0 func:1:m iface:1:0 setconstraint sig:0:0:0:0:0:1",
	"niltype tparam:1:P dup dup param:1:x sig:1:0:0:0:0:0 func:1:m iface:1:0 setconstraint sig:0:0:0:0:0:1 " +
		"niltype tparam:1:Q dup dup param:1:x sig:1:0:0:0:0:0 func:1:n iface:1:0 setconstraint sig:0:0:0:0:0:1",
	// One interface is read twice under the same substitution.
	"univ:any tparam:1:P basic:2 iface:0:1 dup param:1:a swap param:1:b sig:2:0:0:0:0:1 " +
		"univ:any tparam:1:Q basic:2 iface:0:1 dup param:1:a swap param:1:b sig:2:0:0:0:0:1",
	// An array of no elements is not an array of unknown length.
	"basic:2 array:0 basic:2 array:3", "basic:2 array:3 basic:2 array:0", "basic:2 array:0 basic:2 array:0",
	// The second function type uses the type parameter of the first.
	"univ:any tparam:1:P dup dup param:1:a sig:1:0:0:0:0:1 univ:any tparam:1:Q pick:2 param:1:a sig:1:0:0:0:0:1",
	"univ:any tparam:1:P dup dup param:1:a sig:1:0:0:0:0:1 univ:any tparam:1:Q pick:2 param:1:a sig:1:0:0:0:0:1 swap",
	"univ:any tparam:1:P dup dup slice param:1:a sig:1:0:0:0:0:1 univ:any tparam:1:Q pick:2 slice param:1:a sig:1:0:0:0:0:1",
	// Both use a type parameter of neither, and one slice type of it.
	"univ:any tparam:1:F dup slice univ:any tparam:1:P pick:1 param:1:a sig:1:0:0:0:0:1 " +
		"univ:any tparam:1:Q pick:2 param:1:a sig:1:0:0:0:0:1",
	"univ:any tparam:1:F univ:any tparam:1:P pick:1 param:1:a sig:1:0:0:0:0:1 " +
		"univ:any tparam:1:Q pick:2 param:1:a sig:1:0:0:0:0:1",
	// The first has the type parameter of the second in a parameter.
	"univ:any tparam:1:Q dup slice univ:any tparam:1:P pick:1 param:1:a sig:1:0:0:0:0:1 " +
		"pick:2 pick:2 param:1:a sig:1:0:0:0:0:1",
	// A generic function type inside one.
	"univ:any tparam:1:P univ:any tparam:1:I dup param:1:a pick:2 param:1:b sig:2:0:0:0:0:1 param:1:f sig:1:0:0:0:0:1 " +
		"univ:any tparam:1:Q univ:any tparam:1:J dup param:1:a pick:2 param:1:b sig:2:0:0:0:0:1 param:1:f sig:1:0:0:0:0:1",
	"univ:any tparam:1:P univ:any tparam:1:I dup param:1:a pick:2 param:1:b sig:2:0:0:0:0:1 param:1:f sig:1:0:0:0:0:1 " +
		"univ:any tparam:1:Q univ:any tparam:1:J dup param:1:a pick:1 param:1:b sig:2:0:0:0:0:1 param:1:f sig:1:0:0:0:0:1",
	"univ:any tparam:1:P dup slice union:1:1 tparam:1:I dup param:1:a sig:1:0:0:0:0:1 param:1:f sig:1:0:0:0:0:1 " +
		"univ:any tparam:1:Q dup slice union:1:1 tparam:1:J dup param:1:a sig:1:0:0:0:0:1 param:1:f sig:1:0:0:0:0:1",
	"univ:any tparam:1:P dup slice union:1:1 tparam:1:I dup param:1:a sig:1:0:0:0:0:1 param:1:f sig:1:0:0:0:0:1 " +
		"univ:any tparam:1:Q dup pointer union:1:1 tparam:1:J dup param:1:a sig:1:0:0:0:0:1 param:1:f sig:1:0:0:0:0:1",
	"univ:any tparam:1:P univ:any tparam:1:I sig:0:0:0:0:0:1 param:1:f sig:1:0:0:0:0:1 " +
		"univ:any tparam:1:Q sig:0:0:0:0:0:0 param:1:f sig:1:0:0:0:0:1",
	// A generic defined type, an alias and a defined type inside one.
	"tname:1:G basic:2 named univ:any tparam:1:T settparams:1 univ:any tparam:1:P pick:1 param:1:a sig:1:0:0:0:0:1 " +
		"univ:any tparam:1:Q pick:2 param:1:a sig:1:0:0:0:0:1",
	"tname:1:N basic:2 named univ:any tparam:1:P pick:1 param:1:a sig:1:0:0:0:0:1 " +
		"univ:any tparam:1:Q pick:2 param:1:a sig:1:0:0:0:0:1",
	"basic:2 alias:1:A univ:any tparam:1:P pick:1 param:1:a sig:1:0:0:0:0:1 " +
		"univ:any tparam:1:Q pick:2 param:1:a sig:1:0:0:0:0:1",
	"basic:2 alias:1:A univ:any tparam:1:T settparams:1 univ:any tparam:1:P pick:1 param:1:a sig:1:0:0:0:0:1 " +
		"univ:any tparam:1:Q pick:2 param:1:a sig:1:0:0:0:0:1",
	"basic:2 alias:1:A univ:any tparam:1:T settparams:1 dup",
	// Struct, interface and union types inside a generic function type.
	"univ:any tparam:1:P dup field:1:f:0 struct:1 param:1:a sig:1:0:0:0:0:1 " +
		"univ:any tparam:1:Q dup field:1:f:0 struct:1 param:1:a sig:1:0:0:0:0:1",
	"univ:any tparam:1:P dup param:1:x sig:1:0:0:0:0:0 func:1:m iface:1:0 param:1:a sig:1:0:0:0:0:1 " +
		"univ:any tparam:1:Q dup param:1:x sig:1:0:0:0:0:0 func:1:m iface:1:0 param:1:a sig:1:0:0:0:0:1",
	"univ:any tparam:1:P dup slice basic:2 union:2:10 iface:0:1 param:1:a sig:1:0:0:0:0:1 " +
		"univ:any tparam:1:Q dup slice basic:2 union:2:10 iface:0:1 param:1:a sig:1:0:0:0:0:1",
	"univ:any tparam:1:P dup slice pick:1 slice iface:0:2 param:1:a sig:1:0:0:0:0:1 " +
		"univ:any tparam:1:Q dup slice pick:1 slice iface:0:2 param:1:a sig:1:0:0:0:0:1",
	"univ:any tparam:1:P dup iface:0:1 param:1:a sig:1:0:0:0:0:1 univ:any tparam:1:Q dup iface:0:1 param:1:a sig:1:0:0:0:0:1",
	// Interfaces: the same methods in another order, embedded or not.
	"sig:0:0:0:0:0:0 func:1:A sig:0:0:0:0:0:0 func:1:b iface:2:0 sig:0:0:0:0:0:0 func:1:b sig:0:0:0:0:0:0 func:1:A iface:2:0",
	"sig:0:0:0:0:0:0 func:1:A iface:1:0 sig:0:0:0:0:0:0 func:1:b iface:1:1 " +
		"sig:0:0:0:0:0:0 func:1:b sig:0:0:0:0:0:0 func:1:A iface:2:0",
	"sig:0:0:0:0:0:0 func:1:a iface:1:0 sig:0:0:0:0:0:0 func:2:a iface:1:0",
	"sig:0:0:0:0:0:0 func:1:A iface:1:0 sig:0:0:0:0:0:0 func:2:A iface:1:0",
	"sig:0:0:0:0:0:0 func:1:A iface:1:0 basic:2 param:1:x sig:1:0:0:0:0:0 func:1:A iface:1:0",
	"sig:0:0:0:0:0:0 func:1:A iface:1:0 univ:error", "univ:error under univ:error under",
	"basic:17 param:1: sig:0:1:0:0:0:0 func:0:Error iface:1:0 univ:error under",
	"univ:comparable under iface:0:0", "univ:comparable iface:0:1 univ:comparable under",
	"basic:2 iface:0:1 basic:2 iface:0:1 implicit", "basic:2 iface:0:1 basic:17 iface:0:1",
	"basic:2 basic:17 union:2:00 iface:0:1 basic:17 basic:2 union:2:00 iface:0:1",
	"basic:2 union:1:1 iface:0:1 basic:2 iface:0:1", "basic:2 basic:17 iface:0:2 basic:17 basic:2 iface:0:2",
	"basic:2 basic:2 union:2:01 iface:0:1 basic:2 union:1:1 iface:0:1",
	"tname:1:M basic:2 named basic:2 union:2:01 iface:0:1 basic:2 union:1:1 iface:0:1",
	"tname:1:M basic:2 named dup basic:2 union:2:00 iface:0:1 swap iface:0:1",
	// An interface with a method that returns the interface.
	"tname:1:T niltype named dup iface:0:1 param:1: sig:0:1:0:0:0:0 func:1:m iface:1:0 setunder under " +
		"tname:1:U niltype named dup iface:0:1 param:1: sig:0:1:0:0:0:0 func:1:m iface:1:0 setunder under",
	"tname:1:T niltype named dup iface:0:1 param:1: sig:0:1:0:0:0:0 func:1:m iface:1:0 setunder under " +
		"tname:1:U niltype named dup iface:0:1 param:1: sig:0:1:0:0:0:0 func:1:n iface:1:0 setunder under",
	// Unions.
	"basic:2 basic:17 union:2:10 basic:17 basic:2 union:2:01", "basic:2 basic:17 union:2:10 basic:17 basic:2 union:2:10",
	"basic:2 union:1:0 basic:2 basic:2 union:2:00", "basic:2 union:1:1 basic:2 basic:2 union:2:01",
	"basic:0 union:1:0 basic:2 union:1:0", "basic:0 union:1:0 basic:0 basic:0 union:2:00",
	"univ:any union:1:0 univ:any basic:2 union:2:00", "univ:error union:1:0 univ:any union:1:0",
	"tname:1:M basic:2 named union:1:1 basic:2 union:1:0", "tname:1:M basic:2 named union:1:1 tname:1:M basic:2 named union:1:1",
	"tname:1:M niltype named union:1:1 tname:1:M niltype named union:1:0",
	"univ:any tparam:1:P union:1:0 basic:2 union:1:0",
}

// writtenSets are programs written by hand for type sets and
// predicates.
var writtenSets = []string{
	"univ:comparable basic:2 basic:17 union:2:10 iface:0:2", "univ:comparable basic:2 slice basic:17 union:2:00 iface:0:2",
	"univ:comparable basic:2 slice iface:0:2", "univ:comparable sig:0:0:0:0:0:0 func:1:M iface:1:1",
	"univ:comparable univ:error iface:0:2", "basic:2 basic:17 iface:0:2", "basic:2 basic:2 union:2:01 iface:0:1",
	"basic:2 basic:2 union:2:10 iface:0:1", "tname:1:M basic:2 named basic:2 union:2:01 iface:0:1",
	"tname:1:M basic:2 named dup basic:2 union:2:01 iface:0:1 swap iface:0:2",
	"tname:1:M basic:2 named basic:2 union:1:1 iface:0:2", "tname:1:M basic:2 named union:1:1 iface:0:1",
	"tname:1:M niltype named iface:0:1", "tname:1:M niltype named union:1:1 iface:0:1",
	"basic:0 iface:0:1", "basic:0 basic:2 union:2:00 iface:0:1", "basic:0 basic:2 iface:0:2",
	"univ:any basic:2 union:2:00 iface:0:1", "univ:error basic:2 union:2:00 iface:0:1",
	"univ:error basic:2 iface:0:2", "univ:any iface:0:1", "univ:any basic:2 iface:0:2",
	"sig:0:0:0:0:0:0 func:1:M iface:1:0 sig:0:0:0:0:0:0 func:1:M iface:1:1",
	"sig:0:0:0:0:0:0 func:1:M iface:1:0 basic:2 param:1:x sig:1:0:0:0:0:0 func:1:M iface:1:1",
	"sig:0:0:0:0:0:0 func:1:M sig:0:0:0:0:0:0 func:1:M iface:2:0",
	"sig:0:0:0:0:0:0 func:1:m iface:1:0 sig:0:0:0:0:0:0 func:2:m iface:1:0 iface:0:2",
	"sig:0:0:0:0:0:0 func:0:m iface:1:0 sig:0:0:0:0:0:0 func:3:m iface:1:0 iface:0:2",
	"sig:0:0:0:0:0:0 func:0:m iface:1:0 sig:0:0:0:0:0:0 func:1:m iface:1:0 iface:0:2",
	"sig:0:0:0:0:0:0 func:0:m iface:1:0 sig:0:0:0:0:0:0 func:1:n iface:1:0 iface:0:2",
	"sig:0:0:0:0:0:0 func:0:m sig:0:0:0:0:0:0 func:1:m iface:2:0", "sig:0:0:0:0:0:0 func:0:m sig:0:0:0:0:0:0 func:0:m iface:2:0",
	"sig:0:0:0:0:0:0 func:1:a.b iface:1:0 sig:0:0:0:0:0:0 func:1:b iface:1:0 iface:0:2",
	// A type parameter where it must not be.
	"univ:any tparam:1:P iface:0:1", "univ:any tparam:1:P union:1:0 iface:0:1",
	"univ:any tparam:1:P iface:0:1 tparam:1:Q", "univ:any tparam:1:P dup iface:0:1 setconstraint",
	"univ:any tparam:1:P iface:0:1 dup pick:0", "univ:any tparam:1:P univ:any tparam:1:Q pick:1 iface:0:1 setconstraint",
	// An interface that embeds itself, and a union of it.
	"tname:1:C niltype named dup iface:0:1 setunder", "tname:1:C niltype named dup basic:2 union:2:00 iface:0:1 setunder",
	"tname:1:C niltype named dup sig:0:0:0:0:0:0 func:1:M swap iface:1:1 setunder under",
	// Type parameters: what holds for every type of the type set.
	"basic:2 basic:17 union:2:10 tparam:1:P", "basic:2 basic:3 union:2:00 tparam:1:P", "basic:13 basic:17 union:2:00 tparam:1:P",
	"basic:2 slice basic:2 pointer union:2:00 tparam:1:P", "basic:2 slice basic:2 union:2:10 tparam:1:P",
	"basic:18 tparam:1:P", "univ:comparable tparam:1:P", "univ:any tparam:1:P", "univ:error tparam:1:P",
	"basic:2 slice tparam:1:P", "sig:0:0:0:0:0:0 tparam:1:P", "basic:2 basic:17 iface:0:2 tparam:1:P",
	"tname:1:M basic:2 slice named union:1:0 tparam:1:P", "tname:1:M basic:2 slice named union:1:1 tparam:1:P",
	"basic:2 array:2 tparam:1:P", "sig:0:0:0:0:0:0 array:2 tparam:1:P", "basic:2 field:1:f:0 struct:1 tparam:1:P",
	"basic:2 slice field:1:f:0 struct:1 tparam:1:P", "basic:2 slice field:1:f:0 struct:1 univ:comparable iface:0:2 tparam:1:P",
	"niltype tparam:1:P dup dup field:1:f:0 struct:1 union:1:1 setconstraint",
	"niltype tparam:1:P dup dup slice union:1:1 setconstraint", "univ:any tparam:1:P tparam:1:Q",
	"univ:any tparam:1:P dup alias:1:A", "basic:25 tparam:1:P", "basic:20 tparam:1:P", "basic:8 univ:byte union:2:00 tparam:1:P",
	// A variadic parameter that is a type parameter.
	"basic:2 slice union:1:1 tparam:1:P dup param:1:rest sig:1:0:1:0:0:1",
	"basic:2 slice basic:17 slice union:2:00 tparam:1:P dup param:1:rest sig:1:0:1:0:0:1",
	"basic:8 slice basic:17 union:2:00 tparam:1:P dup param:1:rest sig:1:0:1:0:0:1",
	"basic:2 basic:2 slice union:2:00 tparam:1:P dup param:1:rest sig:1:0:1:0:0:1",
	"basic:2 slice basic:2 union:2:00 tparam:1:P dup param:1:rest sig:1:0:1:0:0:1",
	"univ:any tparam:1:P dup param:1:rest sig:1:0:1:0:0:1", "basic:17 tparam:1:P dup param:1:rest sig:1:0:1:0:0:1",
	"tname:1:S basic:2 slice named basic:2 slice union:2:00 tparam:1:P dup param:1:rest sig:1:0:1:0:0:1",
	"tname:1:S basic:17 named basic:8 slice union:2:01 tparam:1:P dup param:1:rest sig:1:0:1:0:0:1",
	// Defined types, generic types and comparable types.
	"tname:1:G basic:2 named univ:any tparam:1:T settparams:1", "tname:1:T niltype named",
	"tname:1:T niltype named field:1:f:0 struct:1", "tname:1:T niltype named array:2",
	"basic:2 slice array:2", "basic:2 basic:2 map field:1:f:0 struct:1", "basic:25 field:1:f:0 struct:1",
	"univ:any field:1:f:0 struct:1", "basic:2 chan:1 pointer array:0", "tname:1:T sig:0:0:0:0:0:0 named",
	"tname:1:T basic:18 named", "tname:1:T basic:2 slice named alias:1:A",
	// A term is comparable when its type set is, not as an interface
	// value is, and a term without an underlying type has no nil.
	"univ:any field:1:x:0 struct:1 union:1:0 tparam:1:P",
	"univ:comparable univ:any field:1:x:0 struct:1 basic:2 union:2:00 iface:0:2",
	"tname:1:T niltype named union:1:0 tparam:1:P",
	// The narrower of two terms that meet, and the first of two that
	// are the same.
	"basic:2 union:1:0 basic:2 union:1:1 iface:0:2", "basic:2 union:1:1 basic:2 union:1:0 iface:0:2",
	"basic:2 alias:1:A basic:2 iface:0:2", "basic:2 basic:2 alias:1:A iface:0:2",
}

// manyTerms returns a program for an interface over a union of count
// array types, one more than Go takes for 101.
func manyTerms(count int) []string {
	var program []string
	for length := range count {
		program = append(program, "basic:2", fmt.Sprint("array:", length))
	}
	return append(program, fmt.Sprintf("union:%d:%s", count, strings.Repeat("0", count)), "iface:0:1")
}

// fixedPairs returns the programs of two types that every recording
// has.
func fixedPairs() [][]string {
	var programs [][]string
	for _, program := range writtenPairs {
		programs = append(programs, strings.Fields(program))
	}
	for _, counts := range [][2]int{{100, 100}, {101, 101}, {100, 101}, {101, 100}, {99, 100}} {
		programs = append(programs, append(manyTerms(counts[0]), manyTerms(counts[1])...))
	}
	return programs
}

// fixedSets returns the programs of one type whose type set and
// predicates every recording has.
func fixedSets() [][]string {
	var programs [][]string
	for _, program := range writtenSets {
		programs = append(programs, strings.Fields(program))
	}
	return append(programs, manyTerms(100), manyTerms(101))
}

// change returns a word with one of its parts changed, or the word.
func (r *recorder) change(word string) string {
	parts := strings.Split(word, ":")
	lower := escape(r.pick(lowerNames))
	switch parts[0] {
	case "basic":
		parts[1] = fmt.Sprint(r.random.IntN(len(types.Typ)))
	case "array":
		parts[1] = fmt.Sprint(r.random.IntN(5) - 1)
	case "chan":
		parts[1] = fmt.Sprint(r.random.IntN(3))
	case "field":
		switch r.random.IntN(3) {
		case 0:
			parts[1] = fmt.Sprint(1 + r.random.IntN(3))
		case 1:
			parts[2] = lower
		default:
			parts[3] = fmt.Sprint(r.random.IntN(2))
		}
	case "struct":
		if len(parts) > 2 {
			parts[len(parts)-1] = escape(r.pick(tags))
		} else if parts[1] != "0" {
			parts = append(parts, "t")
		}
	case "func", "tname":
		if r.random.IntN(2) == 0 {
			parts[1] = fmt.Sprint(1 + r.random.IntN(3))
		} else {
			parts[2] = lower
		}
	case "param", "var", "tparam":
		parts[2] = lower
	case "union":
		tildes := []byte(parts[2])
		at := r.random.IntN(len(tildes))
		tildes[at] ^= 1
		parts[2] = string(tildes)
	case "univ":
		parts[1] = r.pick([]string{"byte", "rune", "error", "any", "comparable"})
	case "sig":
		parts[3] = fmt.Sprint(r.random.IntN(2))
	}
	return strings.Join(parts, ":")
}

// generic returns a program that makes a generic function type whose
// parameters and constraints use its type parameters.
func (r *recorder) generic(depth int) []string {
	var program []string
	count := 1 + r.random.IntN(2)
	for i := range count {
		name := escape(r.pick([]string{"P", "Q", "T", "E"}))
		switch r.random.IntN(7) {
		case 0:
			program = append(program, "univ:comparable", "tparam:1:"+name)
		case 1:
			program = append(program, "basic:2", "basic:17", "union:2:"+r.pick([]string{"00", "10", "11"}), "tparam:1:"+name)
		case 2:
			// A method over the type parameter itself.
			program = append(program, "niltype", "tparam:1:"+name, "dup", "dup", "param:1:x", "sig:1:0:0:0:0:0",
				"func:1:"+r.pick([]string{"m", "M"}), "iface:1:0", "setconstraint")
		case 3:
			program = append(program, r.typ(1)...)
			program = append(program, "tparam:1:"+name)
		case 4, 5:
			if i == 0 {
				program = append(program, "univ:any", "tparam:1:"+name)
				break
			}
			// Types over the type parameter before this one.
			program = append(program, "dup", r.pick([]string{"slice", "pointer", "chan:0"}),
				"union:1:"+r.pick([]string{"0", "1", "1"}))
			if r.random.IntN(2) == 0 {
				program = append(program, "iface:0:1")
			}
			program = append(program, "tparam:1:"+name)
			if r.random.IntN(2) == 0 {
				program = append(program, "swap")
			}
		default:
			program = append(program, "univ:any", "tparam:1:"+name)
		}
	}
	params, results := 1+r.random.IntN(2), r.random.IntN(2)
	for done := range params + results {
		// The type parameter that is which places from the last.
		which := r.random.IntN(count)
		use := fmt.Sprint("pick:", done+which)
		switch r.random.IntN(8) {
		case 0:
			program = append(program, use, "slice")
		case 1:
			program = append(program, use, "pointer")
		case 2:
			program = append(program, "basic:17", fmt.Sprint("pick:", done+which+1), "map")
		case 3:
			// A generic function type over a type parameter of its own
			// and one of the function type around it.
			program = append(program, "univ:any", "tparam:1:I", "dup", "param:1:a",
				fmt.Sprint("pick:", done+which+2), "param:1:b", "sig:2:0:0:0:0:1")
		case 4:
			program = append(program, use, "slice", "union:1:1", "tparam:1:I", "dup", "param:1:a", "sig:1:0:0:0:0:1")
		case 5:
			program = append(program, r.typ(depth)...)
		default:
			program = append(program, use)
		}
		program = append(program, "param:1:"+escape(r.pick(lowerNames)))
	}
	return append(program, fmt.Sprintf("sig:%d:%d:0:0:0:%d", params, results, count))
}

// pair returns a random program that leaves two types to compare: a
// type twice, a type and one that differs in one word, or two types.
func (r *recorder) pair() []string {
	depth := 1 + r.random.IntN(3)
	var first []string
	if r.random.IntN(3) == 0 {
		first = r.generic(depth)
	} else {
		first = r.typ(depth)
	}
	second := slices.Clone(first)
	switch r.random.IntN(8) {
	case 0:
		return append(first, "dup")
	case 1:
		second = r.typ(depth)
	case 2, 3, 4:
		at := r.random.IntN(len(second))
		second[at] = r.change(second[at])
	}
	return append(first, second...)
}
