#!/bin/sh
# Stands in for the go command in the verify-rgopls skill: it answers the
# three questions a language server asks about a folder before it makes a
# view of it, like a Go 1.27 on Linux, and writes each start to the file
# `asked` beside itself: the working directory, the arguments and two
# variables. It uses nothing but what the shell has built in, because it
# is the only program in the PATH of the server.
printf '%s: go %s (GO111MODULE=%s EXTRA=%s)\n' "$PWD" "$*" "${GO111MODULE-unset}" "${EXTRA-unset}" >> "${0%/*}/asked"
case "$1" in
env) printf '{"GOOS":"linux","GOARCH":"amd64","GOPATH":"/gopath","GOROOT":"/goroot"}\n' ;;
list) printf '[go1.1 go1.26 go1.27]\n' ;;
version) printf 'go version go1.27.0 linux/amd64\n' ;;
*) printf 'go: the stand-in has no %s\n' "$1" >&2; exit 2 ;;
esac
