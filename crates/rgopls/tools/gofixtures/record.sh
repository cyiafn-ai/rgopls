#!/bin/sh
# Builds the recorder inside a copy of the gopls module and runs it.
#
#   record.sh table            writes src/cli/table/commands.rs and flags.rs,
#                              src/serve/table/methods.rs and
#                              src/version/modules.rs
#   record.sh seeds            writes src/cli/tests/lines.tsv,
#                              src/serve/tests/sessions.tsv with
#                              settings.tsv, progress.tsv, documents.tsv
#                              and folders.tsv there,
#                              src/settings/tests/seeds.tsv, the seeds
#                              alone, and src/settings/tests/defaults.tsv
#   record.sh all > FILE       records 30,000 argument lists for RGOPLS_LINES
#   record.sh sessions > FILE  records 12,000 sessions for RGOPLS_SESSIONS
#   record.sh settings > FILE  records 100,000 inputs of Options.Set for
#                              RGOPLS_SETTINGS
#
# It needs the go command, which fetches go1.27.0 and gopls v0.24.0 through
# the module proxy. Nothing in the gate runs it.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
crate=$(cd "$here/../.." && pwd)
work=${RGOPLS_RECORD_DIR:-${TMPDIR:-/tmp}/rgopls-record}
export GOTOOLCHAIN=go1.27.0 GOFLAGS=-mod=mod
if [ ! -x "$work/gopls" ] || [ ! -d "$work/src" ]; then
    rm -rf "$work"
    mkdir -p "$work"
    GOBIN="$work" go install golang.org/x/tools/gopls@v0.24.0
    cp -R "$(go env GOMODCACHE)/golang.org/x/tools/gopls@v0.24.0" "$work/src"
    chmod -R u+w "$work/src"
fi
if [ ! -x "$work/dump" ] || [ -n "$(find "$here/dump" "$here/cmd" -name '*.go' -newer "$work/dump")" ]; then
    cp "$here/cmd/rgopls_decide.go" "$work/src/internal/cmd/"
    rm -rf "$work/src/rgoplsdump"
    mkdir "$work/src/rgoplsdump"
    cp "$here"/dump/*.go "$work/src/rgoplsdump/"
    (cd "$work/src" && go build -o "$work/dump" ./rgoplsdump)
fi
case "${1:-}" in
table)
    "$work/dump" -table=commands > "$crate/src/cli/table/commands.rs"
    "$work/dump" -table=flags > "$crate/src/cli/table/flags.rs"
    "$work/dump" -table=methods -src "$work/src" > "$crate/src/serve/table/methods.rs"
    "$work/dump" -table=modules -gopls "$work/gopls" > "$crate/src/version/modules.rs"
    (cd "$crate" && cargo fmt -p rgopls)
    ;;
seeds)
    "$work/dump" -gopls "$work/gopls" -seeds > "$crate/src/cli/tests/lines.tsv"
    for about in sessions settings progress documents folders; do
        "$work/dump" -gopls "$work/gopls" -sessions=0 -about="$about" > "$crate/src/serve/tests/$about.tsv"
    done
    "$work/dump" -src "$work/src" -settings=0 > "$crate/src/settings/tests/seeds.tsv"
    "$work/dump" -table=defaults > "$crate/src/settings/tests/defaults.tsv"
    ;;
all) "$work/dump" -gopls "$work/gopls" ;;
sessions) "$work/dump" -gopls "$work/gopls" -sessions=12000 ;;
settings) "$work/dump" -src "$work/src" -settings=100000 ;;
*)
    echo "usage: record.sh table|seeds|all|sessions|settings" >&2
    exit 2
    ;;
esac
