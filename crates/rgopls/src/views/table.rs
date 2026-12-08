//! What gopls v0.24.0, built with go1.27.0, judges build constraints
//! with on each system it runs on, and the ports it makes views for.
//! `tools/gofixtures/record.sh table` writes this file from the `go`
//! command and gopls's `preferredPorts`. Do not edit it.

use super::port::Host;

/// One set of tool tags.
const TAGS_0: &[&str] = &[
    "goexperiment.regabiwrappers",
    "goexperiment.regabiargs",
    "goexperiment.jsonv2",
    "goexperiment.greenteagc",
    "goexperiment.randomizedheapbase64",
    "goexperiment.sizespecializedmalloc",
    "ppc64.power8",
];

/// One set of tool tags.
const TAGS_1: &[&str] = &[
    "goexperiment.dwarf5",
    "goexperiment.jsonv2",
    "goexperiment.greenteagc",
    "goexperiment.randomizedheapbase64",
    "goexperiment.sizespecializedmalloc",
    "386.sse2",
];

/// One set of tool tags.
const TAGS_2: &[&str] = &[
    "goexperiment.regabiwrappers",
    "goexperiment.regabiargs",
    "goexperiment.dwarf5",
    "goexperiment.jsonv2",
    "goexperiment.greenteagc",
    "goexperiment.randomizedheapbase64",
    "goexperiment.sizespecializedmalloc",
    "amd64.v1",
];

/// One set of tool tags.
const TAGS_3: &[&str] = &[
    "goexperiment.dwarf5",
    "goexperiment.jsonv2",
    "goexperiment.greenteagc",
    "goexperiment.randomizedheapbase64",
    "goexperiment.sizespecializedmalloc",
    "arm.5",
    "arm.6",
    "arm.7",
];

/// One set of tool tags.
const TAGS_4: &[&str] = &[
    "goexperiment.regabiwrappers",
    "goexperiment.regabiargs",
    "goexperiment.dwarf5",
    "goexperiment.jsonv2",
    "goexperiment.greenteagc",
    "goexperiment.randomizedheapbase64",
    "goexperiment.sizespecializedmalloc",
    "arm64.v8.0",
];

/// One set of tool tags.
const TAGS_5: &[&str] = &[
    "goexperiment.regabiwrappers",
    "goexperiment.regabiargs",
    "goexperiment.jsonv2",
    "goexperiment.greenteagc",
    "goexperiment.randomizedheapbase64",
    "goexperiment.sizespecializedmalloc",
    "amd64.v1",
];

/// One set of tool tags.
const TAGS_6: &[&str] = &[
    "goexperiment.regabiwrappers",
    "goexperiment.regabiargs",
    "goexperiment.jsonv2",
    "goexperiment.greenteagc",
    "goexperiment.randomizedheapbase64",
    "goexperiment.sizespecializedmalloc",
    "arm64.v8.0",
];

/// One set of tool tags.
const TAGS_7: &[&str] = &[
    "goexperiment.dwarf5",
    "goexperiment.jsonv2",
    "goexperiment.greenteagc",
    "goexperiment.randomizedheapbase64",
    "goexperiment.sizespecializedmalloc",
    "wasm.satconv",
    "wasm.signext",
];

/// One set of tool tags.
const TAGS_8: &[&str] = &[
    "goexperiment.regabiwrappers",
    "goexperiment.regabiargs",
    "goexperiment.dwarf5",
    "goexperiment.jsonv2",
    "goexperiment.greenteagc",
    "goexperiment.randomizedheapbase64",
    "goexperiment.sizespecializedmalloc",
];

/// One set of tool tags.
const TAGS_9: &[&str] = &[
    "goexperiment.dwarf5",
    "goexperiment.jsonv2",
    "goexperiment.greenteagc",
    "goexperiment.randomizedheapbase64",
    "goexperiment.sizespecializedmalloc",
    "mips.hardfloat",
];

/// One set of tool tags.
const TAGS_10: &[&str] = &[
    "goexperiment.dwarf5",
    "goexperiment.jsonv2",
    "goexperiment.greenteagc",
    "goexperiment.randomizedheapbase64",
    "goexperiment.sizespecializedmalloc",
    "mips64.hardfloat",
];

/// One set of tool tags.
const TAGS_11: &[&str] = &[
    "goexperiment.dwarf5",
    "goexperiment.jsonv2",
    "goexperiment.greenteagc",
    "goexperiment.randomizedheapbase64",
    "goexperiment.sizespecializedmalloc",
    "mips64le.hardfloat",
];

/// One set of tool tags.
const TAGS_12: &[&str] = &[
    "goexperiment.dwarf5",
    "goexperiment.jsonv2",
    "goexperiment.greenteagc",
    "goexperiment.randomizedheapbase64",
    "goexperiment.sizespecializedmalloc",
    "mipsle.hardfloat",
];

/// One set of tool tags.
const TAGS_13: &[&str] = &[
    "goexperiment.regabiwrappers",
    "goexperiment.regabiargs",
    "goexperiment.dwarf5",
    "goexperiment.jsonv2",
    "goexperiment.greenteagc",
    "goexperiment.randomizedheapbase64",
    "goexperiment.sizespecializedmalloc",
    "ppc64.power8",
];

/// One set of tool tags.
const TAGS_14: &[&str] = &[
    "goexperiment.regabiwrappers",
    "goexperiment.regabiargs",
    "goexperiment.dwarf5",
    "goexperiment.jsonv2",
    "goexperiment.greenteagc",
    "goexperiment.randomizedheapbase64",
    "goexperiment.sizespecializedmalloc",
    "ppc64le.power8",
];

/// One set of tool tags.
const TAGS_15: &[&str] = &[
    "goexperiment.regabiwrappers",
    "goexperiment.regabiargs",
    "goexperiment.dwarf5",
    "goexperiment.jsonv2",
    "goexperiment.greenteagc",
    "goexperiment.randomizedheapbase64",
    "goexperiment.sizespecializedmalloc",
    "riscv64.rva20u64",
];

/// The release of Go that gopls was built with: the 27 of go1.27.
pub const RELEASE: u32 = 27;

/// Every system and processor, sorted by both names.
pub const HOSTS: &[Host] = &[
    Host::new("aix", "ppc64", true, TAGS_0),
    Host::new("android", "386", true, TAGS_1),
    Host::new("android", "amd64", true, TAGS_2),
    Host::new("android", "arm", true, TAGS_3),
    Host::new("android", "arm64", true, TAGS_4),
    Host::new("darwin", "amd64", true, TAGS_5),
    Host::new("darwin", "arm64", true, TAGS_6),
    Host::new("dragonfly", "amd64", true, TAGS_2),
    Host::new("freebsd", "386", true, TAGS_1),
    Host::new("freebsd", "amd64", true, TAGS_2),
    Host::new("freebsd", "arm", true, TAGS_3),
    Host::new("freebsd", "arm64", true, TAGS_4),
    Host::new("illumos", "amd64", true, TAGS_2),
    Host::new("ios", "amd64", true, TAGS_5),
    Host::new("ios", "arm64", true, TAGS_6),
    Host::new("js", "wasm", false, TAGS_7),
    Host::new("linux", "386", true, TAGS_1),
    Host::new("linux", "amd64", true, TAGS_2),
    Host::new("linux", "arm", true, TAGS_3),
    Host::new("linux", "arm64", true, TAGS_4),
    Host::new("linux", "loong64", true, TAGS_8),
    Host::new("linux", "mips", true, TAGS_9),
    Host::new("linux", "mips64", true, TAGS_10),
    Host::new("linux", "mips64le", true, TAGS_11),
    Host::new("linux", "mipsle", true, TAGS_12),
    Host::new("linux", "ppc64", true, TAGS_13),
    Host::new("linux", "ppc64le", true, TAGS_14),
    Host::new("linux", "riscv64", true, TAGS_15),
    Host::new("linux", "s390x", true, TAGS_8),
    Host::new("netbsd", "386", true, TAGS_1),
    Host::new("netbsd", "amd64", true, TAGS_2),
    Host::new("netbsd", "arm", true, TAGS_3),
    Host::new("netbsd", "arm64", true, TAGS_4),
    Host::new("openbsd", "386", true, TAGS_1),
    Host::new("openbsd", "amd64", true, TAGS_2),
    Host::new("openbsd", "arm", true, TAGS_3),
    Host::new("openbsd", "arm64", true, TAGS_4),
    Host::new("openbsd", "ppc64", false, TAGS_13),
    Host::new("openbsd", "riscv64", true, TAGS_15),
    Host::new("plan9", "386", false, TAGS_1),
    Host::new("plan9", "amd64", false, TAGS_2),
    Host::new("plan9", "arm", false, TAGS_3),
    Host::new("solaris", "amd64", true, TAGS_2),
    Host::new("wasip1", "wasm", false, TAGS_7),
    Host::new("windows", "386", true, TAGS_1),
    Host::new("windows", "amd64", true, TAGS_2),
    Host::new("windows", "arm64", true, TAGS_4),
];

/// The ports gopls makes a view for when a file is not for the port of
/// its folder, in gopls's order of preference: a system and a processor
/// each. gopls lists some twice, and only the first of two counts.
pub const PORTS: &[(&str, &str)] = &[
    ("darwin", "amd64"),
    ("darwin", "arm64"),
    ("linux", "amd64"),
    ("linux", "arm64"),
    ("windows", "amd64"),
    ("linux", "arm"),
    ("linux", "386"),
    ("windows", "386"),
    ("aix", "ppc64"),
    ("dragonfly", "amd64"),
    ("freebsd", "386"),
    ("freebsd", "amd64"),
    ("freebsd", "arm"),
    ("freebsd", "arm64"),
    ("illumos", "amd64"),
    ("linux", "ppc64"),
    ("linux", "ppc64le"),
    ("linux", "mips"),
    ("linux", "mipsle"),
    ("linux", "mips64"),
    ("linux", "mips64le"),
    ("linux", "riscv64"),
    ("linux", "s390x"),
    ("android", "386"),
    ("android", "amd64"),
    ("android", "arm"),
    ("android", "arm64"),
    ("ios", "arm64"),
    ("ios", "amd64"),
    ("js", "wasm"),
    ("netbsd", "386"),
    ("netbsd", "amd64"),
    ("netbsd", "arm"),
    ("netbsd", "arm64"),
    ("openbsd", "386"),
    ("openbsd", "amd64"),
    ("openbsd", "arm"),
    ("openbsd", "arm64"),
    ("openbsd", "mips64"),
    ("plan9", "386"),
    ("plan9", "amd64"),
    ("plan9", "arm"),
    ("solaris", "amd64"),
    ("windows", "arm"),
    ("windows", "arm64"),
    ("freebsd", "riscv64"),
    ("linux", "loong64"),
    ("linux", "sparc64"),
    ("openbsd", "ppc64"),
    ("openbsd", "riscv64"),
    ("wasip1", "wasm"),
];
