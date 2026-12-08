#!/bin/sh
# Runs the Go tests in this directory inside a copy of gopls v0.24.0, so
# that they can call the unexported code of the upstream marker runner.
# Usage: dump.sh <directory for the answers> [test name pattern]
set -eu
out=$(mkdir -p "$1" && cd "$1" && pwd)
pattern=${2:-TestRgoplsDump}
here=$(cd "$(dirname "$0")" && pwd)
export GOTOOLCHAIN=go1.27.0
go mod download golang.org/x/tools/gopls@v0.24.0 2>/dev/null || true
source=$(go env GOMODCACHE)/golang.org/x/tools/gopls@v0.24.0
copy=${TMPDIR:-/tmp}/rgopls-gopls-v0.24.0
if [ ! -d "$copy" ]; then
    cp -R "$source" "$copy"
    chmod -R u+w "$copy"
fi
cp "$here"/*_test.go "$copy/internal/test/marker/"
cd "$copy"
RGOPLS_DUMP_DIR=$out go test ./internal/test/marker -run "$pattern" -count=1
