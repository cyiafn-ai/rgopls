#!/bin/sh
# Plays one session to two language servers with lsp.sh and says whether
# they said the same and ended the same, for the verify-rgopls skill.
# The time of a log message is not compared, and neither is the order of
# the messages: gopls writes its log from a thread of its own. The token
# of work-done progress is not compared either: a server draws it. Nor is
# the time a load of packages took. The highlights of an answer are
# compared in the order of the text: gopls writes them in the order of a
# Go map, which changes from run to run.
set -eu

[ "$#" -eq 3 ] || {
    printf '%s\n' "usage: lsp-same.sh <session file> <server> <other server>" >&2
    exit 64
}
here=$(dirname "$0")
session=$1

# Puts the highlights of each answer that has some in the order of the
# text. An item is {"range":{...},"kind":n}, and its first four numbers
# are the lines and characters of its range.
in_order() {
    awk '
    {
        at = index($0, "\"result\":[{\"range\":")
        if (at == 0 || $0 !~ /"kind":[0-9]\}\]/) { print; next }
        head = substr($0, 1, at + 9)
        rest = substr($0, at + 10)
        last = index(rest, "}]")
        tail = substr(rest, last + 1)
        count = split(substr(rest, 1, last), item, /\},\{/)
        for (i = 1; i <= count; i++) {
            if (i > 1) item[i] = "{" item[i]
            if (i < count) item[i] = item[i] "}"
            digits = item[i]
            gsub(/[^0-9]+/, " ", digits)
            split(digits, number, " ")
            key[i] = sprintf("%09d%09d%09d%09d", number[1], number[2], number[3], number[4])
        }
        for (i = 2; i <= count; i++) {
            for (j = i; j > 1 && key[j - 1] > key[j]; j--) {
                held = key[j]; key[j] = key[j - 1]; key[j - 1] = held
                held = item[j]; item[j] = item[j - 1]; item[j - 1] = held
            }
        }
        line = head
        for (i = 1; i <= count; i++) line = line (i > 1 ? "," : "") item[i]
        print line tail
    }'
}

play() {
    code=0
    said=$("$here/lsp.sh" "$session" "$1") || code=$?
    printf '%s\n' "$said" |
        sed -E -e 's|[0-9]{4}/[0-9]{2}/[0-9]{2} [0-9]{2}:[0-9]{2}:[0-9]{2}|<time>|' \
            -e 's|"token":"[0-9]+"|"token":"<drawn>"|' \
            -e 's|duration=[^\\"]*|duration=<taken>|' |
        in_order |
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
