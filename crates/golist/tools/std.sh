#!/bin/sh
# Compares the listing of this crate with the one of the go command for
# a module that imports every package of the standard library a module
# may import, and for every package of the standard library with its
# tests, on the real GOROOT of Go 1.27, for linux on amd64 with cgo.
#
#	crates/golist/tools/std.sh
#
# It makes the module and hands it to module.sh, which compares.
set -eu
export GOTOOLCHAIN=go1.27.0 GOFLAGS= GOWORK=off
work=$(mktemp -d)
mkdir -p "$work/m/a"
printf 'module example.com/all\n\ngo 1.27\n' > "$work/m/go.mod"
{
	printf 'package a\n\nimport (\n'
	go list std | grep -v -e '^vendor/' -e '^internal/' -e '/internal/' -e '/internal$' |
		sed 's/.*/	_ "&"/'
	printf ')\n'
} > "$work/m/a/a.go"
# The files are old, so that the go command reads the module the way it
# reads GOROOT: through its index.
find "$work/m" -exec touch -d 2020-01-01 {} +
# The module and every package of the standard library are asked for,
# so each is listed with its tests.
exec "$(dirname "$0")/module.sh" "$work/m" ./... $(go list std)
