#!/bin/sh
# Plays one session to two language servers with lsp.sh and says whether
# they said the same and ended the same, for the verify-rgopls skill.
# The time of a log message is not compared, and neither is the order of
# the messages: gopls writes its log from a thread of its own. The token
# of work-done progress is not compared either: a server draws it. Nor is
# the time a load of packages took.
set -eu

[ "$#" -eq 3 ] || {
    printf '%s\n' "usage: lsp-same.sh <session file> <server> <other server>" >&2
    exit 64
}
here=$(dirname "$0")
session=$1

play() {
    code=0
    said=$("$here/lsp.sh" "$session" "$1") || code=$?
    printf '%s\n' "$said" |
        sed -E -e 's|[0-9]{4}/[0-9]{2}/[0-9]{2} [0-9]{2}:[0-9]{2}:[0-9]{2}|<time>|' \
            -e 's|"token":"[0-9]+"|"token":"<drawn>"|' \
            -e 's|duration=[^\\"]*|duration=<taken>|' |
        sort
    printf 'exit code %s\n' "$code"
}

one=$(play "$2")
other=$(play "$3")
if [ "$one" = "$other" ]; then
    printf 'same: %s lines, the last is "%s"\n' "$(printf '%s\n' "$one" | wc -l)" "$(printf '%s\n' "$one" | tail -n 1)"
    exit 0
fi
printf '%s\n' "different" "--- $2" "$one" "--- $3" "$other"
exit 1
