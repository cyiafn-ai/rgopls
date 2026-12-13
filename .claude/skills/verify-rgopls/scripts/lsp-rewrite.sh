#!/bin/sh
# Plays a session with lsp.sh, one message a second, to each server named,
# and rewrites a file on disk three and a half seconds into each session
# without a word to the server, for the verify-rgopls skill. The file has
# its first text when a session starts. Prints the answers of each server
# but the one to initialize, then whether all servers answered the same.
set -eu

[ "$#" -ge 5 ] || {
    printf '%s\n' "usage: lsp-rewrite.sh <session file> <file> <first text> <second text> <server>..." >&2
    exit 64
}
here=$(dirname "$0")
session=$1
file=$2
first=$3
second=$4
shift 4

same=yes
before=
for server in "$@"; do
    printf "$first" > "$file"
    (sleep 3.5 && printf "$second" > "$file") &
    answers=$(LSP_PAUSE=1 "$here/lsp.sh" "$session" "$server" | grep '"id":' | grep -v '"capabilities"' | sort) || true
    wait
    printf '%s\n%s\n' "--- $server" "$answers"
    [ -z "$before" ] || [ "$answers" = "$before" ] || same=no
    before=$answers
done
[ "$same" = yes ] || {
    printf '%s\n' "different"
    exit 1
}
printf '%s\n' "same"
