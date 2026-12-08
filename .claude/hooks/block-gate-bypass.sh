#!/bin/sh
# Claude Code PreToolUse hook for Bash. Reads the tool call as JSON on stdin
# and blocks (exit 2) commands that would skip or unhook the git hooks, which
# are this repository's only quality gate.
call=$(cat)

blocked() {
    printf '%s\n' "Blocked: $1 The git hooks are the only quality gate here; make \`cargo xtask check\` pass instead. See CLAUDE.md." >&2
    exit 2
}

if printf '%s' "$call" | grep -q -e '--no-v'; then
    blocked 'this skips the git hooks (--no-verify).'
fi
if printf '%s' "$call" | grep -q -i -e 'hooksPath'; then
    blocked 'this changes where git looks for hooks. Use `cargo xtask install-hooks` to install them.'
fi
if printf '%s' "$call" | grep -q -E 'git[^;&|]*[[:space:]]commit[[:space:]]([^;&|]*[[:space:]])?-[a-mo-zA-Z]*n'; then
    blocked 'this looks like `git commit -n`, which skips the git hooks.'
fi
exit 0
