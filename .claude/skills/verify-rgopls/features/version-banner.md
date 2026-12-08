# Version banner

Until the language server exists, the `rgopls` binary prints its name and
version and exits.

## Sub-features

- Prints `rgopls <version>` and a newline on stdout, and exits with 0. The
  version is `version` under `[workspace.package]` in the root `Cargo.toml`.
- Ignores its arguments.
- Exits with 1, printing nothing, when stdout cannot be written.

## How to get to it (user POV)

- A contributor runs `cargo run -p rgopls`.
- An editor starts the release binary, `target/release/rgopls`.

## Driving it with control.sh

Preconditions: the baseline in `README.md`.

```sh
$C capture "$RUN" version-banner-cargo-run -- cargo run --quiet --locked -p rgopls
$C capture "$RUN" version-banner-release-build -- cargo build --quiet --locked --release -p rgopls
$C capture "$RUN" version-banner-release -- target/release/rgopls
$C capture "$RUN" version-banner-arguments -- target/release/rgopls serve --unknown-flag
$C capture "$RUN" version-banner-full-stdout -- sh -c 'target/release/rgopls > /dev/full'
```

- Expected for `cargo-run`, `release` and `arguments`: exit code 0, stdout is
  exactly `rgopls <version>`, stderr is empty.
- Expected for `release-build`: exit code 0.
- Expected for `full-stdout`: exit code 1, stdout and stderr empty.

## Gotchas

- Closing stdout with `>&-` does not make the write fail, because the Rust
  standard library treats a closed stdout as success. `/dev/full` does, and it
  exists on Linux only.
- The release profile sets `panic = "abort"` and fat LTO, so the release
  binary is a different build from `cargo run`. Drive both.
