# rgopls

A drop-in replacement for [gopls](https://go.dev/gopls/), the Go language
server, written in Rust with no dependencies beyond the standard library.

The project is at its starting line: the repository holds the workspace, the
quality gate and a placeholder binary. The language server is not written yet.

## Working here

```sh
cargo xtask install-hooks   # once per clone
cargo xtask check           # everything a commit must pass
```

The git hooks run the whole gate on every commit and push, CI runs it again on
every pull request, and every change reaches `main` through a pull request.
The rules are in [CLAUDE.md](CLAUDE.md).
