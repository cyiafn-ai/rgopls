#!/bin/sh
# Runs two programs with the same arguments and says whether they wrote
# the same to both streams and ended the same, for the verify-rgopls
# skill. Each program runs twice, once for each stream. Usage is in
# ../features/command-line.md.
set -eu
LC_ALL=C
export LC_ALL

[ "$#" -ge 2 ] || {
    printf '%s\n' "usage: cli-same.sh <program> <other program> [arguments]" >&2
    exit 64
}
one=$1
other=$2
shift 2

# What a program wrote to each stream and how it ended. The mark behind
# the output keeps the new lines at its end, which $() would drop.
ran() {
    program=$1
    shift
    out=$(code=0; "$program" "$@" 2> /dev/null || code=$?; printf 'x%s' "$code")
    err=$("$program" "$@" 2>&1 > /dev/null || true; printf x)
    printf '%s\n--- stderr\n%s\n--- exit code %s\n' "${out%x*}" "${err%x}" "${out##*x}"
}

first=$(ran "$one" "$@")
second=$(ran "$other" "$@")
if [ "$first" = "$second" ]; then
    printf 'same: %s bytes, the last line is "%s"\n' "${#first}" "$(printf '%s\n' "$first" | tail -n 1)"
    exit 0
fi
printf '%s\n' "different" "--- $one" "$first" "--- $other" "$second"
exit 1
