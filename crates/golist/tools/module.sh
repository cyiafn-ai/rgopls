#!/bin/sh
# Compares the listing of this crate with the one of the go command for
# a module on this machine, with its tests as gopls asks, on the real
# GOROOT of Go 1.27 and the module cache of this machine, for linux on
# amd64 with cgo.
#
#	crates/golist/tools/module.sh <directory> <patterns>
#
# It prints the number of packages when the two are equal byte for byte,
# and why this crate leaves the listing to the go command where it does.
# The go command gets an empty build cache, and the files it and the
# cgo tool write there are named <testmain> and <cgo> on both sides.
# The two listings stay in the directory for temporary files, and their
# names are printed when they differ. A go.work file counts only when
# GOWORK says so, as with GOWORK=auto for a workspace.
set -eu
export GOTOOLCHAIN=go1.27.0 GOFLAGS= GOWORK="${GOWORK:-off}"
repo=$(cd "$(dirname "$0")/../../.." && pwd)
dir=$(cd "$1" && pwd)
shift
work=$(mktemp -d)
goroot=$(go env GOROOT)
GOMODCACHE=$(go env GOMODCACHE)
export GOMODCACHE
fields=Name,ImportPath,Error,Dir,GoFiles,IgnoredGoFiles,IgnoredOtherFiles,CFiles,CgoFiles,CXXFiles,MFiles,HFiles,FFiles,SFiles,SwigFiles,SwigCXXFiles,SysoFiles,TestGoFiles,XTestGoFiles,CompiledGoFiles,DepOnly,Imports,ImportMap,TestImports,XTestImports,ForTest,DepsErrors,Module,EmbedFiles
cached="$work/cache/[0-9a-f]{2}/[0-9a-f]+-d"
(cd "$dir" && GOCACHE="$work/cache" go list -e "-json=$fields" -compiled=true -test=true \
	-export=false -deps=true -find=false -pgo=off -- "$@") |
	sed -E -e "/\"GoFiles\": \[/{n;s#$cached#\\\\u003ctestmain\\\\u003e#;}" \
		-e "s#$cached#\\\\u003ccgo\\\\u003e#" > "$work/go.json"
if ! (cd "$repo" && cargo run --quiet --release -p golist --example bench -- \
	json "$goroot" "$dir" "$@") > "$work/rust.json" 2> "$work/rust.err"; then
	echo "left to the go command, which lists $(grep -c '^{' "$work/go.json") packages: $(head -c 300 "$work/rust.err" | tr '\n' ' ')"
	exit 1
fi
cat "$work/rust.err" >&2
if cmp -s "$work/go.json" "$work/rust.json"; then
	echo "equal: $(grep -c '^{' "$work/go.json") packages, $(wc -c < "$work/go.json") bytes"
else
	echo "the listings differ: diff $work/go.json $work/rust.json"
	exit 1
fi
