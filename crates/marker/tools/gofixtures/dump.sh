#!/bin/sh
# Runs Go tests of this repository inside a copy of gopls v0.24.0, so that
# they can call the unexported code of an upstream package.
#
# Usage: dump.sh <directory of _test.go files> <gopls package> <directory for the answers>
# For example, from the root of the repository:
#   crates/marker/tools/gofixtures/dump.sh crates/marker/tools/gofixtures \
#       internal/test/marker crates/marker/src/testdata
set -eu
tests=$(cd "$1" && pwd)
package=$2
out=$(mkdir -p "$3" && cd "$3" && pwd)
export GOTOOLCHAIN=go1.27.0
go mod download golang.org/x/tools/gopls@v0.24.0 2>/dev/null || true
source=$(go env GOMODCACHE)/golang.org/x/tools/gopls@v0.24.0
copy=${TMPDIR:-/tmp}/rgopls-gopls-v0.24.0
if [ ! -d "$copy" ]; then
    cp -R "$source" "$copy"
    chmod -R u+w "$copy"
fi
# Upstream's tests take every toolchain of the module cache out of PATH and
# run the first other `go` they find, so go1.27.0 gets a name of its own.
goroot=${TMPDIR:-/tmp}/rgopls-go1.27.0
ln -sfn "$(go env GOROOT)" "$goroot"
PATH=$goroot/bin:$PATH
export PATH
cp "$tests"/*_test.go "$copy/$package/"
cd "$copy"
RGOPLS_DUMP_DIR=$out go test "./$package" -run TestRgoplsDump -count=1
