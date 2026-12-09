#!/bin/sh
# Compares the listing of this crate with the one of the go command for
# well-known modules, each at its latest version from the Go module
# proxy, to see what real go.mod files ask for.
#
#	crates/golist/tools/survey.sh <work directory> [module ...]
#
# For each module of survey.txt, or each one named, it downloads the
# module into a module cache of its own under the work directory,
# copies it to a directory that can be written, lets the go command
# list it once with the network on, so that the cache holds what a
# build leaves there, and hands the copy to module.sh with the network
# off. It prints a line for each module: equal with the number of
# packages, the files of two listings that differ, or why this crate
# leaves the module to the go command. A module that was copied before
# is not fetched again. All of survey.txt takes 20 GB and an hour.
#
# The proxy's copy of a module has no vendor directory and none of the
# modules nested in its repository, so a replace line for a directory
# beside the module finds nothing. Such a module says nothing here.
set -eu
tools=$(cd "$(dirname "$0")" && pwd)
work=$(mkdir -p "$1" && cd "$1" && pwd)
shift
export GOTOOLCHAIN=go1.27.0 GOMODCACHE="$work/mod" GOWORK=off
# The toolchain is a module of the cache too: fetch it while the
# network is on.
go version > /dev/null
if [ $# -eq 0 ]; then
	# shellcheck disable=SC2046
	set -- $(cat "$tools/survey.txt")
fi
for module in "$@"; do
	dir=$work/src/$(printf %s "$module" | tr / _)
	if [ ! -d "$dir" ]; then
		from=$(GOFLAGS=-modcacherw go mod download -json "$module@latest" |
			sed -n 's/^\t"Dir": "\(.*\)",$/\1/p')
		if [ -z "$from" ]; then
			echo "$module: no download"
			continue
		fi
		rm -rf "$dir.new"
		mkdir -p "$dir.new"
		cp -R "$from/." "$dir.new/"
		chmod -R u+w "$dir.new"
		(cd "$dir.new" && GOFLAGS=-modcacherw go list -e -test -deps ./... > /dev/null 2>&1) || true
		mv "$dir.new" "$dir"
	fi
	echo "$module: $(GOPROXY=off "$tools/module.sh" "$dir" ./... 2>&1 | tail -n 1)"
done
