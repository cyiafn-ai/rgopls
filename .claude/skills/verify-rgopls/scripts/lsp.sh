#!/bin/sh
# Plays a session to a language server over its standard streams, for the
# verify-rgopls skill. The session file has one JSON message a line. Each is
# sent behind its Content-Length header, with a pause after it, and then the
# input ends. Prints the messages the server sends, one a line, and exits
# with the exit code of the server. With LSP_SERVER_PATH set, the server
# runs with that as its PATH: an empty directory there is a machine
# without a go command. Usage is in ../features/language-server.md.
set -eu
LC_ALL=C
export LC_ALL

[ "$#" -ge 2 ] || {
    printf '%s\n' "usage: lsp.sh <session file> <server> [arguments of the server]" >&2
    exit 64
}
session=$1
shift
[ -f "$session" ] || {
    printf '%s\n' "lsp.sh: no session file $session" >&2
    exit 64
}
if [ -n "${LSP_SERVER_PATH+set}" ]; then
    set -- env "PATH=$LSP_SERVER_PATH" "$@"
fi

feed() {
    while IFS= read -r body; do
        printf 'Content-Length: %d\r\n\r\n%s' "${#body}" "$body"
        sleep "${LSP_PAUSE:-0.2}"
    done < "$session"
}

# A body is one line of JSON, so the header of the next message follows it
# on the same line.
unframe() {
    tr -d '\r' | sed 's/Content-Length: [0-9]*$//' | awk 'length'
}

# The exit code of the server leaves the pipeline on descriptor 3, and what
# the server said on descriptor 4.
exec 4>&1
code=$(
    {
        feed | { "$@" 3>&- 4>&- && echo 0 >&3 || echo "$?" >&3; } | unframe >&4 3>&-
    } 3>&1
)
exec 4>&-
exit "$code"
