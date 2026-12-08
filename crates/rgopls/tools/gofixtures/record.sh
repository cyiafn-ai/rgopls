#!/bin/sh
# Builds the recorder inside a copy of the gopls module and runs it.
#
#   record.sh table            writes src/cli/table/commands.rs and flags.rs
#   record.sh seeds            writes src/cli/tests/lines.tsv, the seeds alone
#   record.sh all > FILE       records 30,000 argument lists for RGOPLS_LINES
#
# It needs the go command, which fetches go1.27.0 and gopls v0.24.0 through
# the module proxy. Nothing in the gate runs it.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
crate=$(cd "$here/../.." && pwd)
work=${RGOPLS_RECORD_DIR:-${TMPDIR:-/tmp}/rgopls-record}
export GOTOOLCHAIN=go1.27.0 GOFLAGS=-mod=mod
if [ ! -x "$work/dump" ] || [ "$here/dump/main.go" -nt "$work/dump" ] || [ "$here/cmd/rgopls_decide.go" -nt "$work/dump" ]; then
    rm -rf "$work"
    mkdir -p "$work"
    GOBIN="$work" go install golang.org/x/tools/gopls@v0.24.0
    cp -R "$(go env GOMODCACHE)/golang.org/x/tools/gopls@v0.24.0" "$work/src"
    chmod -R u+w "$work/src"
    cp "$here/cmd/rgopls_decide.go" "$work/src/internal/cmd/"
    mkdir "$work/src/rgoplsdump"
    cp "$here/dump/main.go" "$work/src/rgoplsdump/"
    (cd "$work/src" && go build -o "$work/dump" ./rgoplsdump)
fi
case "${1:-}" in
table)
    "$work/dump" -table=commands > "$crate/src/cli/table/commands.rs"
    "$work/dump" -table=flags > "$crate/src/cli/table/flags.rs"
    (cd "$crate" && cargo fmt -p rgopls)
    ;;
seeds) "$work/dump" -gopls "$work/gopls" -seeds > "$crate/src/cli/tests/lines.tsv" ;;
all) "$work/dump" -gopls "$work/gopls" ;;
*)
    echo "usage: record.sh table|seeds|all" >&2
    exit 2
    ;;
esac
