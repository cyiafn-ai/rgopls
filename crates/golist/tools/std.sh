#!/bin/sh
# Compares the listing of this crate with the one of the go command for
# a module that imports every package of the standard library a module
# may import, and for every package of the standard library with its
# tests, on the real GOROOT of Go 1.27, for linux on amd64 with cgo.
#
#	crates/golist/tools/std.sh
#
# It prints the number of packages when the two are equal byte for byte.
# The go command gets an empty build cache, and the files it and the
# cgo tool write there are named <testmain> and <cgo> on both sides.
# The work directory stays in the directory for temporary files, and
# its name is printed when the two differ.
set -eu
export GOTOOLCHAIN=go1.27.0 GOFLAGS= GOWORK=off
repo=$(cd "$(dirname "$0")/../../.." && pwd)
work=$(mktemp -d)
goroot=$(go env GOROOT)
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
fields=Name,ImportPath,Error,Dir,GoFiles,IgnoredGoFiles,IgnoredOtherFiles,CFiles,CgoFiles,CXXFiles,MFiles,HFiles,FFiles,SFiles,SwigFiles,SwigCXXFiles,SysoFiles,TestGoFiles,XTestGoFiles,CompiledGoFiles,DepOnly,Imports,ImportMap,TestImports,XTestImports,ForTest,DepsErrors,Module,EmbedFiles
# The module and every package of the standard library are asked for,
# so each is listed with its tests.
std=$(go list std)
cached="$work/cache/[0-9a-f]{2}/[0-9a-f]+-d"
(cd "$work/m" && GOCACHE="$work/cache" go list -e "-json=$fields" -compiled=true -test=true \
	-export=false -deps=true -find=false -pgo=off -- ./... $std) |
	sed -E -e "/\"GoFiles\": \[/{n;s#$cached#\\\\u003ctestmain\\\\u003e#;}" \
		-e "s#$cached#\\\\u003ccgo\\\\u003e#" > "$work/go.json"
(cd "$repo" && cargo run --quiet --release -p golist --example bench -- \
	json "$goroot" "$work/m" ./... $std) > "$work/rust.json"
if cmp -s "$work/go.json" "$work/rust.json"; then
	echo "equal: $(grep -c '^{' "$work/go.json") packages, $(wc -c < "$work/go.json") bytes"
else
	echo "the listings differ: diff $work/go.json $work/rust.json"
	exit 1
fi
