#!/bin/sh
# Stands in for the go command in the verify-rgopls skill: it answers the
# three questions a language server asks about a folder before it makes a
# view of it, like a Go 1.27 on Linux, and fails when it is asked to list
# packages, so that the load of the view fails. It writes each start to
# the file `asked` beside itself: the working directory, the arguments
# and two variables. It uses nothing but what the shell has built in,
# because it is the only program in the PATH of the server.
printf '%s: go %s (GO111MODULE=%s EXTRA=%s)\n' "$PWD" "$*" "${GO111MODULE-unset}" "${EXTRA-unset}" >> "${0%/*}/asked"
case "$*" in
*ReleaseTags*) asked=tags ;;
*) asked=$1 ;;
esac
case "$asked" in
env) printf '{"GOOS":"linux","GOARCH":"amd64","GOPATH":"/gopath","GOROOT":"/goroot"}\n' ;;
tags) printf '[go1.1 go1.26 go1.27]\n' ;;
version) printf 'go version go1.27.0 linux/amd64\n' ;;
*) printf 'go: the stand-in has no %s\n' "$1" >&2; exit 2 ;;
esac
