//! Written by `tools/gofixtures/record.sh` from gopls itself. Do not edit.

use super::super::command::{Flag, Kind};

/// `-otel`: text.
const OTEL: Flag = Flag {
    names: &["otel"],
    kind: Kind::Text,
    default: "",
    help: "export telemetry to specified OpenTelemetry collector address (e.g. http://localhost:4318)",
};

/// `-profile.alloc`: text.
const PROFILE_ALLOC: Flag = Flag {
    names: &["profile.alloc"],
    kind: Kind::Text,
    default: "",
    help: "write alloc profile to this file",
};

/// `-profile.block`: text.
const PROFILE_BLOCK: Flag = Flag {
    names: &["profile.block"],
    kind: Kind::Text,
    default: "",
    help: "write block profile to this file",
};

/// `-profile.cpu`: text.
const PROFILE_CPU: Flag = Flag {
    names: &["profile.cpu"],
    kind: Kind::Text,
    default: "",
    help: "write CPU profile to this file",
};

/// `-profile.mem`: text.
const PROFILE_MEM: Flag = Flag {
    names: &["profile.mem"],
    kind: Kind::Text,
    default: "",
    help: "write memory profile to this file",
};

/// `-profile.trace`: text.
const PROFILE_TRACE: Flag = Flag {
    names: &["profile.trace"],
    kind: Kind::Text,
    default: "",
    help: "write trace log to this file",
};

/// `-remote`: text.
const REMOTE: Flag = Flag {
    names: &["remote"],
    kind: Kind::Text,
    default: "",
    help: "forward all commands to a remote lsp specified by this flag. With no special prefix, this is assumed to be a TCP address. If prefixed by 'unix;', the subsequent address is assumed to be a unix domain socket. If 'auto', or prefixed by 'auto;', the remote address is automatically resolved based on the executing environment.",
};

/// `-remote.debug`: text.
const REMOTE_DEBUG: Flag = Flag {
    names: &["remote.debug"],
    kind: Kind::Text,
    default: "",
    help: "when used with -remote=auto, the -debug value used to start the daemon",
};

/// `-remote.listen.timeout`: duration.
const REMOTE_LISTEN_TIMEOUT: Flag = Flag {
    names: &["remote.listen.timeout"],
    kind: Kind::Duration,
    default: "1m0s",
    help: "when used with -remote=auto, the -listen.timeout value used to start the daemon",
};

/// `-remote.logfile`: text.
const REMOTE_LOGFILE: Flag = Flag {
    names: &["remote.logfile"],
    kind: Kind::Text,
    default: "",
    help: "when used with -remote=auto, the -logfile value used to start the daemon",
};

/// `-v`, `-verbose`: bool.
const VERBOSE: Flag = Flag {
    names: &["v", "verbose"],
    kind: Kind::Bool,
    default: "false",
    help: "verbose output",
};

/// `-vv`, `-veryverbose`: bool.
const VERYVERBOSE: Flag = Flag {
    names: &["vv", "veryverbose"],
    kind: Kind::Bool,
    default: "false",
    help: "very verbose output",
};

/// `-debug`: text.
const DEBUG: Flag = Flag {
    names: &["debug"],
    kind: Kind::Text,
    default: "",
    help: "serve debug information on the supplied address",
};

/// `-listen`: text.
const LISTEN: Flag = Flag {
    names: &["listen"],
    kind: Kind::Text,
    default: "",
    help: "address on which to listen for remote connections. If prefixed by 'unix;', the subsequent address is assumed to be a unix domain socket. Otherwise, TCP is used.",
};

/// `-listen.timeout`: duration.
const LISTEN_TIMEOUT: Flag = Flag {
    names: &["listen.timeout"],
    kind: Kind::Duration,
    default: "0s",
    help: "when used with -listen, shut down the server when there are no connected clients for this duration",
};

/// `-logfile`: text.
const LOGFILE: Flag = Flag {
    names: &["logfile"],
    kind: Kind::Text,
    default: "",
    help: "filename to log to. if value is \"auto\", then logging to a default output file is enabled",
};

/// `-mcp.listen`: text.
const MCP_LISTEN: Flag = Flag {
    names: &["mcp.listen"],
    kind: Kind::Text,
    default: "",
    help: "experimental: address on which to listen for model context protocol connections. If port is localhost:0, pick a random port in localhost instead.",
};

/// `-mode`: text.
const MODE: Flag = Flag {
    names: &["mode"],
    kind: Kind::Text,
    default: "",
    help: "no effect",
};

/// `-rpc.trace`: bool.
const RPC_TRACE: Flag = Flag {
    names: &["rpc.trace"],
    kind: Kind::Bool,
    default: "false",
    help: "print the full rpc trace in lsp inspector format",
};

/// `-json`: bool.
const JSON: Flag = Flag {
    names: &["json"],
    kind: Kind::Bool,
    default: "false",
    help: "outputs in json format.",
};

/// `-severity`: text.
const SEVERITY: Flag = Flag {
    names: &["severity"],
    kind: Kind::Text,
    default: "warning",
    help: "minimum diagnostic severity (hint, info, warning, or error)",
};

/// `-d`, `-diff`: bool.
const DIFF: Flag = Flag {
    names: &["d", "diff"],
    kind: Kind::Bool,
    default: "false",
    help: "display diffs instead of edited file content",
};

/// `-exec`: bool.
const EXEC: Flag = Flag {
    names: &["exec"],
    kind: Kind::Bool,
    default: "false",
    help: "execute the first matching code action",
};

/// `-kind`: text.
const KIND: Flag = Flag {
    names: &["kind"],
    kind: Kind::Text,
    default: "",
    help: "comma-separated list of code action kinds to filter",
};

/// `-l`, `-list`: bool.
const LIST: Flag = Flag {
    names: &["l", "list"],
    kind: Kind::Bool,
    default: "false",
    help: "display names of edited files",
};

/// `-preserve`: bool.
const PRESERVE: Flag = Flag {
    names: &["preserve"],
    kind: Kind::Bool,
    default: "false",
    help: "with -write, make copies of original files",
};

/// `-title`: text.
const TITLE: Flag = Flag {
    names: &["title"],
    kind: Kind::Text,
    default: "",
    help: "regular expression to match title",
};

/// `-w`, `-write`: bool.
const WRITE: Flag = Flag {
    names: &["w", "write"],
    kind: Kind::Bool,
    default: "false",
    help: "write edited content to source files",
};

/// `-exec`: bool.
const EXEC_2: Flag = Flag {
    names: &["exec"],
    kind: Kind::Bool,
    default: "false",
    help: "execute the first matching code lens",
};

/// `-json`: bool.
const JSON_2: Flag = Flag {
    names: &["json"],
    kind: Kind::Bool,
    default: "false",
    help: "emit output in JSON format",
};

/// `-markdown`: bool.
const MARKDOWN: Flag = Flag {
    names: &["markdown"],
    kind: Kind::Bool,
    default: "false",
    help: "support markdown in responses",
};

/// `-instructions`: bool.
const INSTRUCTIONS: Flag = Flag {
    names: &["instructions"],
    kind: Kind::Bool,
    default: "false",
    help: "if set, print gopls' MCP instructions and exit",
};

/// `-listen`: text.
const LISTEN_2: Flag = Flag {
    names: &["listen"],
    kind: Kind::Text,
    default: "",
    help: "the address on which to run the mcp server",
};

/// `-logfile`: text.
const LOGFILE_2: Flag = Flag {
    names: &["logfile"],
    kind: Kind::Text,
    default: "",
    help: "filename to log to; if unset, logs to stderr",
};

/// `-rpc.trace`: bool.
const RPC_TRACE_2: Flag = Flag {
    names: &["rpc.trace"],
    kind: Kind::Bool,
    default: "false",
    help: "print MCP rpc traces; cannot be used with -listen",
};

/// `-json`: bool.
const JSON_3: Flag = Flag {
    names: &["json"],
    kind: Kind::Bool,
    default: "false",
    help: "emit document links in JSON format",
};

/// `-d`, `-declaration`: bool.
const DECLARATION: Flag = Flag {
    names: &["d", "declaration"],
    kind: Kind::Bool,
    default: "false",
    help: "include the declaration of the specified identifier in the results",
};

/// `-anon`: bool.
const ANON: Flag = Flag {
    names: &["anon"],
    kind: Kind::Bool,
    default: "false",
    help: "hide any fields that may contain user names, file names, or source code",
};

/// `-matcher`: text.
const MATCHER: Flag = Flag {
    names: &["matcher"],
    kind: Kind::Text,
    default: "",
    help: "specifies the type of matcher: fuzzy, fastfuzzy, casesensitive, or caseinsensitive.\nThe default is caseinsensitive.",
};

/// The flags of `gopls`.
pub const GOPLS: &[Flag] = &[
    OTEL,
    PROFILE_ALLOC,
    PROFILE_BLOCK,
    PROFILE_CPU,
    PROFILE_MEM,
    PROFILE_TRACE,
    REMOTE,
    REMOTE_DEBUG,
    REMOTE_LISTEN_TIMEOUT,
    REMOTE_LOGFILE,
    VERBOSE,
    VERYVERBOSE,
];

/// The flags of `gopls serve`.
pub const GOPLS_SERVE: &[Flag] = &[
    DEBUG,
    LISTEN,
    LISTEN_TIMEOUT,
    LOGFILE,
    MCP_LISTEN,
    MODE,
    RPC_TRACE,
];

/// The flags of `gopls version`.
pub const GOPLS_VERSION: &[Flag] = &[JSON];

/// The flags of `gopls help`.
pub const GOPLS_HELP: &[Flag] = &[];

/// The flags of `gopls api-json`.
pub const GOPLS_API_JSON: &[Flag] = &[];

/// The flags of `gopls licenses`.
pub const GOPLS_LICENSES: &[Flag] = &[];

/// The flags of `gopls call_hierarchy`.
pub const GOPLS_CALL_HIERARCHY: &[Flag] = &[];

/// The flags of `gopls check`.
pub const GOPLS_CHECK: &[Flag] = &[SEVERITY];

/// The flags of `gopls codeaction`.
pub const GOPLS_CODEACTION: &[Flag] = &[DIFF, EXEC, KIND, LIST, PRESERVE, TITLE, WRITE];

/// The flags of `gopls codelens`.
pub const GOPLS_CODELENS: &[Flag] = &[DIFF, EXEC_2, LIST, PRESERVE, WRITE];

/// The flags of `gopls definition`.
pub const GOPLS_DEFINITION: &[Flag] = &[JSON_2, MARKDOWN];

/// The flags of `gopls execute`.
pub const GOPLS_EXECUTE: &[Flag] = &[DIFF, LIST, PRESERVE, WRITE];

/// The flags of `gopls folding_ranges`.
pub const GOPLS_FOLDING_RANGES: &[Flag] = &[];

/// The flags of `gopls format`.
pub const GOPLS_FORMAT: &[Flag] = &[DIFF, LIST, PRESERVE, WRITE];

/// The flags of `gopls mcp`.
pub const GOPLS_MCP: &[Flag] = &[INSTRUCTIONS, LISTEN_2, LOGFILE_2, RPC_TRACE_2];

/// The flags of `gopls highlight`.
pub const GOPLS_HIGHLIGHT: &[Flag] = &[];

/// The flags of `gopls implementation`.
pub const GOPLS_IMPLEMENTATION: &[Flag] = &[];

/// The flags of `gopls imports`.
pub const GOPLS_IMPORTS: &[Flag] = &[DIFF, LIST, PRESERVE, WRITE];

/// The flags of `gopls remote`.
pub const GOPLS_REMOTE: &[Flag] = &[];

/// The flags of `gopls remote sessions`.
pub const GOPLS_REMOTE_SESSIONS: &[Flag] = &[];

/// The flags of `gopls remote debug`.
pub const GOPLS_REMOTE_DEBUG: &[Flag] = &[];

/// The flags of `gopls links`.
pub const GOPLS_LINKS: &[Flag] = &[JSON_3];

/// The flags of `gopls prepare_rename`.
pub const GOPLS_PREPARE_RENAME: &[Flag] = &[];

/// The flags of `gopls references`.
pub const GOPLS_REFERENCES: &[Flag] = &[DECLARATION];

/// The flags of `gopls rename`.
pub const GOPLS_RENAME: &[Flag] = &[DIFF, LIST, PRESERVE, WRITE];

/// The flags of `gopls semtok`.
pub const GOPLS_SEMTOK: &[Flag] = &[];

/// The flags of `gopls signature`.
pub const GOPLS_SIGNATURE: &[Flag] = &[];

/// The flags of `gopls stats`.
pub const GOPLS_STATS: &[Flag] = &[ANON];

/// The flags of `gopls symbols`.
pub const GOPLS_SYMBOLS: &[Flag] = &[];

/// The flags of `gopls workspace_symbol`.
pub const GOPLS_WORKSPACE_SYMBOL: &[Flag] = &[MATCHER];

/// The flags of `gopls vulncheck`.
pub const GOPLS_VULNCHECK: &[Flag] = &[];
