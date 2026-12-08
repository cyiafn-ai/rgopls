#!/bin/sh
# Records what Go makes of directories as packages: see record_test.go.
#
#   record.sh seeds            the gate's file, src/tests/testdata/import.tsv
#   record.sh <count> <file>   the seeds and random changes of them
#   record.sh tree <dir> <file>  every directory under <dir>, as on disk
#
# The recorder has to run inside the go command's own source tree. The Go
# toolchain is read-only, so this makes a copy of it out of hard links
# under $RGOPLS_WORK (default /tmp/rgopls-importfixtures) once, and puts
# the recorder into the copy.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
work=${RGOPLS_WORK:-/tmp/rgopls-importfixtures}
goroot=$(GOTOOLCHAIN=go1.27.0 go env GOROOT)
if [ ! -x "$work/goroot/bin/go" ]; then
    mkdir -p "$work"
    cp -al "$goroot" "$work/goroot" 2>/dev/null || cp -a "$goroot" "$work/goroot"
fi
into=$work/goroot/src/cmd/go/internal/modindex
cp "$here/record_test.go" "$into/zz_rgopls_record_test.go"
cp "$here/seeds_test.go" "$into/zz_rgopls_seeds_test.go"
cp "$here/scan_seeds_test.go" "$into/zz_rgopls_scan_seeds_test.go"
tree=
if [ "$1" = seeds ]; then
    count=0
    out=$here/../../src/tests/testdata/import.tsv
elif [ "$1" = tree ]; then
    count=0
    tree=$2
    out=$3
else
    count=$1
    out=$2
fi
cd "$work"
RGOPLS_OUT=$out RGOPLS_N=$count RGOPLS_SEED=${RGOPLS_SEED:-1} RGOPLS_TREE=$tree \
    GOROOT=$work/goroot GOTOOLCHAIN=local GOFLAGS= \
    "$work/goroot/bin/go" test cmd/go/internal/modindex -count=1 -run '^TestRgoplsRecord$' -v \
    | grep -v '^=== RUN'
