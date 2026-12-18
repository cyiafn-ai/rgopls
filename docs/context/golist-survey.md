---
name: golist survey of real modules
description: Read before choosing a golist slice or claiming golist equals go list on real projects
---

Thread "Build package loading", 2026-12-09. Measured, not guessed: 38 well-known open-source modules at their latest version from the Go proxy, each listed as gopls asks (`./...`, `-test`, `-deps`, `-compiled`) by go 1.27.0 and by golist, offline, compared byte for byte.

How (committed with PR 101): `crates/golist/tools/survey.sh <work directory> [module ...]` downloads each module of `tools/survey.txt` into its own module cache (`<work>/mod`), copies it to `<work>/src/<name>`, lets go list it once with the network on, then hands it to `tools/module.sh` with GOPROXY=off. One line per module: equal with the package count, the two files that differ, or why golist leaves it to go. The work directory on this machine is `/tmp/survey` (may be gone; 17 GB, an hour to rebuild, a rerun on existing copies takes minutes). Public downloads only, nothing of the project goes out.

Result after PR 98: 23 equal, none different, 15 declined.

Result with PR 101 (retract, tool and ignore lines): 30 equal, none different, 8 declined.
- Equal: cobra 155 packages, gin 377, logrus, testify, mux, chi, fzf, lazygit 497, delve 433, caddy 1,161, hugo 3,527, prometheus 1,864, minio 1,436, rclone 2,209, nats-server, go-ethereum 1,593, pebble, badger, golangci-lint 1,550, containerd 1,440, helm 1,465, kind, client-go 1,162, grpc 1,164, protobuf, x/tools 850, gopls 971, aws-sdk-go-v2, telegraf 6,623, and the otel collector root (0 packages: its packages are in nested modules).
- Declined: `exclude` 4 (compose, consul, loki, traefik), `replace` with a version 1 (syncthing; loki and traefik have one too), `toolchain go1.27.4` 1 (cli: `NewerGo`, though go with GOTOOLCHAIN=local lists it, and gopls sets local), a replacement directory that the proxy zip lacks 2 (etcd, terraform: say nothing).
- `replace` with a directory and vendor cannot be measured this way: the proxy's zip leaves out nested modules and vendor directories.

Result with PR 103 (exclude lines): 31 equal, none different, 7 declined. compose (1,381 packages) is the one gained. Of the other three with an exclude line, consul stops at a replacement directory that the proxy zip lacks, loki at `replace` with a version, traefik at `NewerGo` (`go 1.27.0` with `toolchain go1.27.4`; it has versioned replace lines too). Left: `replace` with a version 2 (syncthing, loki), toolchain line 2 (cli, traefik), not measurable 3 (etcd, terraform, consul).

Result with PR 110 (versioned replace, 2026-12-10): 32 equal, syncthing (740 packages) gained. loki now stops at a replacement directory the proxy zip lacks; left: toolchain line 2 (cli, traefik), not measurable 4.

PR 112 (toolchain line) and PR 114 (vendor, go >= 1.17 alone) followed; vendor is not measurable by the survey (proxy zips drop vendor/). Next by the old order: go.work replace, `...` without modules, GOPATH packages, a cache of scanned directories.

So the order by modules gained (mine, not confirmed by the owner): 1. `replace` with a version; 2. the toolchain line with GOTOOLCHAIN=local; then vendor, go.work replace, `...` without modules, GOPATH packages, a cache of scanned directories. Before those, cheap: read dependencies' go.mod with gomodfile `parse_lax` (golist-exclude.md).

Open question for the lead and the owner (not asked yet): golist holds Go 1.27.0's rules alone (release tags, godebug table, module rules). A user's go command can be another release, and a `toolchain` line can switch it. The server must run go wherever the Go in use is not 1.27.
