//! The build of gopls v0.24.0 that rgopls says it is: the Go release and
//! the modules of `gopls version -json`. `tools/gofixtures/record.sh table`
//! writes this file from the gopls binary. Do not edit it.

use super::Module;

/// The Go release that built it.
pub const GO_VERSION: &str = "go1.27.0";

/// The main module.
pub const MAIN: Module = Module {
    path: "golang.org/x/tools/gopls",
    version: "v0.24.0",
    sum: "h1:nPO/LffYa4sP62Ueuema5PPnZPGaZjGl+vZGvbTek4g=",
};

/// The modules it depends on, sorted by path.
pub const DEPS: &[Module] = &[
    Module {
        path: "github.com/BurntSushi/toml",
        version: "v1.6.0",
        sum: "h1:dRaEfpa2VI55EwlIW72hMRHdWouJeRF7TPYhI+AUQjk=",
    },
    Module {
        path: "github.com/fatih/camelcase",
        version: "v1.0.0",
        sum: "h1:hxNvNX/xYBp0ovncs8WyWZrOrpBNub/JfaMvbURyft8=",
    },
    Module {
        path: "github.com/fatih/gomodifytags",
        version: "v1.17.1-0.20250423142747-f3939df9aa3c",
        sum: "h1:dDSgAjoOMp8da3egfz0t2S+t8RGOpEmEXZubcGuc0Bg=",
    },
    Module {
        path: "github.com/fatih/structtag",
        version: "v1.2.0",
        sum: "h1:/OdNE99OxoI/PqaW/SuSK9uxxT3f/tcSZgon/ssNSx4=",
    },
    Module {
        path: "github.com/fsnotify/fsnotify",
        version: "v1.9.0",
        sum: "h1:2Ml+OJNzbYCTzsxtv8vKSFD9PbJjmhYF14k/jKC7S9k=",
    },
    Module {
        path: "github.com/google/jsonschema-go",
        version: "v0.4.3",
        sum: "h1:/DBOLZTfDow7pe2GmaJNhltueGTtDKICi8V8p+DQPd0=",
    },
    Module {
        path: "github.com/modelcontextprotocol/go-sdk",
        version: "v1.8.0",
        sum: "h1:KIvahhYqwtbeniWVPs3TcXEA7b8jEtwfBpOTAI+Urx4=",
    },
    Module {
        path: "github.com/segmentio/asm",
        version: "v1.2.1",
        sum: "h1:DTNbBqs57ioxAD4PrArqftgypG4/qNpXoJx8TVXxPR0=",
    },
    Module {
        path: "github.com/segmentio/encoding",
        version: "v0.5.4",
        sum: "h1:OW1VRern8Nw6ITAtwSZ7Idrl3MXCFwXHPgqESYfvNt0=",
    },
    Module {
        path: "github.com/yosida95/uritemplate/v3",
        version: "v3.0.2",
        sum: "h1:Ed3Oyj9yrmi9087+NczuL5BwkIc4wvTb5zIM+UJPGz4=",
    },
    Module {
        path: "golang.org/x/exp/typeparams",
        version: "v0.0.0-20260908205506-85c1c2202aba",
        sum: "h1:ZoZmFkcuQ289xJilBm9Ck3W+/okrhXc4LUpbtKFQE4k=",
    },
    Module {
        path: "golang.org/x/mod",
        version: "v0.41.0",
        sum: "h1:qJmnOUb4YB+FsEuM3HcWucdZASCPGhsX6uljO6pog0c=",
    },
    Module {
        path: "golang.org/x/oauth2",
        version: "v0.37.0",
        sum: "h1:JUlcxA8oAtauLfiH8FX2/FkAWHAdi0QtGCGc+hofE98=",
    },
    Module {
        path: "golang.org/x/sync",
        version: "v0.23.0",
        sum: "h1:KameEIfc1IkluZyXWLn39Wd4tURc6GbCiISGiZm2bQk=",
    },
    Module {
        path: "golang.org/x/sys",
        version: "v0.48.0",
        sum: "h1:bbX/i/6MgT9BVLM9RT1thmxL04yeTAhbEz4SyadbXoo=",
    },
    Module {
        path: "golang.org/x/telemetry",
        version: "v0.0.0-20260924152758-ed294f943157",
        sum: "h1:DftxASHKl6JolFPqoN+2WrFO53JvkHwRXvFqf8gsivA=",
    },
    Module {
        path: "golang.org/x/text",
        version: "v0.42.0",
        sum: "h1:JbOZXgfeCPU9gacVtYliJqOhD+zhrEqK4LfdpmlUZqI=",
    },
    Module {
        path: "golang.org/x/time",
        version: "v0.16.0",
        sum: "h1:vMb6ptszcQMkcwiRTAuNNU50gom6++Q/6gY2hDM6VDE=",
    },
    Module {
        path: "golang.org/x/tools",
        version: "v0.51.1-0.20261014163302-24a65270771e",
        sum: "h1:OKD783ebWgqIZn7EAQNP944SpADpjJ8k4XI3nJAeB4o=",
    },
    Module {
        path: "golang.org/x/vuln",
        version: "v1.8.0",
        sum: "h1:clG4qBU6zH5VKjti8n5j8BBuYzoSha392xXMkXS351U=",
    },
    Module {
        path: "honnef.co/go/tools",
        version: "v0.8.1",
        sum: "h1:+JKf3xJ1ni4CwrhVg4/pqsfPGP6vNAXcKbMXJodYx3w=",
    },
    Module {
        path: "mvdan.cc/gofumpt",
        version: "v0.12.0",
        sum: "h1:1Lbudkz2kpM9Cjz2pL4M19u7q+GaEhCTNf7N9mfpcho=",
    },
    Module {
        path: "mvdan.cc/xurls/v2",
        version: "v2.6.0",
        sum: "h1:3NTZpeTxYVWNSokW3MKeyVkz/j7uYXYiMtXRUfmjbgI=",
    },
];
