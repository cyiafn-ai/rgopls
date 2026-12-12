#!/bin/sh
# Stands in for the go command in the verify-rgopls skill: it answers the
# three questions a language server asks about a folder before it makes a
# view of it, like a Go 1.27 on Linux, and fails when it is asked to list
# packages, so that the load of the view fails. When the file `listing`
# beside it holds anything, it lists what the file holds instead, and
# says that the compiler is gc on amd64. Asked to tidy a module it
# changes nothing and says nothing. It writes each start to the
# file `asked` beside itself: the working directory, the arguments and
# two variables. It uses nothing but what the shell has built in,
# because it is the only program in the PATH of the server.
printf '%s: go %s (GO111MODULE=%s EXTRA=%s)\n' "$PWD" "$*" "${GO111MODULE-unset}" "${EXTRA-unset}" >> "${0%/*}/asked"
case "$*" in
*ReleaseTags*) asked=tags ;;
*) asked=$1 ;;
esac
listing=${0%/*}/listing
if [ "$asked" = list ] && [ -s "$listing" ]; then
    case "$*" in
    *context.GOARCH*) printf 'amd64 gc\n' ;;
    *) while IFS= read -r line; do printf '%s\n' "$line"; done < "$listing" ;;
    esac
    exit 0
fi
case "$asked" in
env) printf '{"GOOS":"linux","GOARCH":"amd64","GOPATH":"/gopath","GOROOT":"/goroot"}\n' ;;
tags) printf '[go1.1 go1.26 go1.27]\n' ;;
version) printf 'go version go1.27.0 linux/amd64\n' ;;
mod) ;;
*) printf 'go: the stand-in has no %s\n' "$1" >&2; exit 2 ;;
esac
