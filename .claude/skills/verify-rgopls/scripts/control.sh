#!/bin/sh
# Driver for the verify-rgopls skill. Every drive happens in a disposable
# sandbox: a snapshot of the working tree as its own git repository, beside a
# bare remote. Proof is written to target/verify/<run>/evidence/ and survives
# cleanup. Usage is in ../SKILL.md.
set -eu

checkout=$(git rev-parse --show-toplevel)
runs="$checkout/target/verify"

die() {
    printf '%s\n' "control.sh: $1" >&2
    exit 1
}

# A hash of every tracked and untracked-but-not-ignored file in the checkout.
fingerprint() {
    (cd "$checkout" && git ls-files -co --exclude-standard -z | xargs -0 sha256sum 2>/dev/null | sha256sum | cut -d' ' -f1)
}

run_dir() {
    [ -n "${1:-}" ] || die "name a run, as printed by 'start'"
    [ -f "$runs/$1/sandbox-path" ] || die "no run named '$1' under $runs"
    printf '%s\n' "$runs/$1"
}

start() {
    run="$(date +%Y%m%dT%H%M%S)-$$"
    mkdir -p "$runs/$run/evidence"
    sandbox=$(mktemp -d "${TMPDIR:-/tmp}/rgopls-verify.XXXXXX")
    printf '%s\n' "$sandbox" > "$runs/$run/sandbox-path"
    fingerprint > "$runs/$run/fingerprint"
    mkdir "$sandbox/repo"
    (cd "$checkout" && git ls-files -co --exclude-standard -z | tar --null --ignore-failed-read -T - -cf -) | tar -xf - -C "$sandbox/repo"
    git init --quiet --bare --initial-branch=main "$sandbox/remote.git"
    cd "$sandbox/repo"
    git init --quiet --initial-branch=main .
    git config user.name "verify-rgopls"
    git config user.email "verify-rgopls@localhost"
    git config commit.gpgsign false
    git remote add origin "$sandbox/remote.git"
    git add -A
    git commit --quiet -m "Snapshot of the working tree under test"
    git checkout --quiet -b work
    printf '%s\n' "$run"
}

doctor() {
    dir=$(run_dir "${1:-}")
    sandbox=$(cat "$dir/sandbox-path")
    [ -d "$sandbox/repo/.git" ] || die "the sandbox at $sandbox is gone; start a new run"
    [ "$(cat "$dir/fingerprint")" = "$(fingerprint)" ] || die "the checkout changed since this run started; start a new run"
    pinned=$(sed -n 's/^channel = "\(.*\)"$/\1/p' "$sandbox/repo/rust-toolchain.toml")
    active=$(cd "$sandbox/repo" && rustc --version | cut -d' ' -f2)
    [ "$pinned" = "$active" ] || die "rustc is $active but rust-toolchain.toml pins $pinned"
    printf '%s\n' "ok: sandbox $sandbox, rustc $active, snapshot matches the checkout"
}

# Runs a command in the sandbox repository and records the command, its exit
# code, stdout and stderr. Exits with the command's own exit code.
capture() {
    dir=$(run_dir "${1:-}")
    label=${2:-}
    [ -n "$label" ] && [ "${3:-}" = "--" ] || die "usage: capture <run> <label> -- <command>"
    shift 3
    sandbox=$(cat "$dir/sandbox-path")
    out="$dir/evidence/$label"
    status=0
    (cd "$sandbox/repo" && "$@") > "$out.stdout" 2> "$out.stderr" || status=$?
    {
        printf '$ %s\n' "$*"
        printf 'exit code: %s\n' "$status"
        printf '%s\n' '--- stdout'
        cat "$out.stdout"
        printf '%s\n' '--- stderr'
        cat "$out.stderr"
    } > "$out.txt"
    rm "$out.stdout" "$out.stderr"
    cat "$out.txt"
    return "$status"
}

sandbox() {
    dir=$(run_dir "${1:-}")
    printf '%s/repo\n' "$(cat "$dir/sandbox-path")"
}

cleanup() {
    dir=$(run_dir "${1:-}")
    sandbox=$(cat "$dir/sandbox-path")
    case "$sandbox" in
        */rgopls-verify.??????) rm -rf "$sandbox" ;;
        *) die "refusing to remove '$sandbox': it is not a sandbox this script made" ;;
    esac
    printf '%s\n' "removed $sandbox; evidence kept in $dir/evidence"
}

command=${1:-}
[ $# -gt 0 ] && shift
case "$command" in
    start) start ;;
    doctor) doctor "$@" ;;
    capture) capture "$@" ;;
    sandbox) sandbox "$@" ;;
    cleanup) cleanup "$@" ;;
    *) die "usage: control.sh <start | doctor <run> | sandbox <run> | capture <run> <label> -- <command> | cleanup <run>>" ;;
esac
