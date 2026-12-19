//! The tools gopls offers over MCP: their names, descriptions and
//! schemas as gopls's `addToolByName` and the SDK's schema inference
//! give them, which of them a session offers, and the function of each.

use std::io::Write;

use mcp::Tool;

use super::{search, workspace};
use crate::serve::server::Server;
use crate::settings::{Settings, Switches};

/// A [`Tool`].
const fn entry(
    name: &'static str,
    description: &'static str,
    input: &'static str,
    output: Option<&'static str>,
) -> Tool {
    Tool {
        name,
        description,
        input,
        output,
    }
}

/// How many of [`TOOLS`] gopls offers unless told otherwise: the first.
const DEFAULTS: usize = 8;

/// Every tool, in gopls's order: the default ones, then the others.
const TOOLS: [Tool; 12] = [
    entry(
        "go_workspace",
        "Summarize the Go programming language workspace",
        r#"{"type":"object","properties":{"dir":{"type":"string","description":"the optional workspace directory path or file URI to inspect"}},"additionalProperties":false}"#,
        None,
    ),
    entry(
        "go_package_api",
        "Provides a summary of a Go package API",
        r#"{"type":"object","properties":{"packagePaths":{"type":["null","array"],"items":{"type":"string"},"description":"the go package paths to describe"}},"required":["packagePaths"],"additionalProperties":false}"#,
        None,
    ),
    entry(
        "go_diagnostics",
        "Provides Go workspace diagnostics.\n\nChecks for parse and build errors across the entire Go workspace. If provided,\n\"files\" holds absolute paths for active files, on which additional linting is\nperformed.\n",
        r#"{"type":"object","properties":{"files":{"type":["null","array"],"items":{"type":"string"},"description":"absolute paths to active files, if any"}},"additionalProperties":false}"#,
        None,
    ),
    entry(
        "go_rename_symbol",
        "Renames a symbol in the Go workspace\n\nFor example, given arguments {\"file\": \"/path/to/foo.go\", \"symbol\": \"Foo\", \"new_name\": \"Bar\"},\ngo_rename_symbol returns the edits necessary to rename the symbol \"Foo\" (located in the file foo.go) to\n\"Bar\" across the Go workspace.",
        r#"{"type":"object","properties":{"file":{"type":"string","description":"the absolute path to the file containing the symbol"},"symbol":{"type":"string","description":"the symbol or qualified symbol"},"new_name":{"type":"string","description":"the new name for the symbol"}},"required":["file","symbol","new_name"],"additionalProperties":false}"#,
        None,
    ),
    entry(
        "go_symbol_references",
        "Provides the locations of references to a (possibly qualified)\npackage-level Go symbol referenced from the current file.\n\nFor example, given arguments {\"file\": \"/path/to/foo.go\", \"name\": \"Foo\"},\ngo_symbol_references returns references to the symbol \"Foo\" declared\nin the current package.\n\nSimilarly, given arguments {\"file\": \"/path/to/foo.go\", \"name\": \"lib.Bar\"},\ngo_symbol_references returns references to the symbol \"Bar\" in the imported lib\npackage.\n\nFinally, symbol references supporting querying fields and methods: symbol\n\"T.M\" selects the \"M\" field or method of the \"T\" type (or value), and \"lib.T.M\"\ndoes the same for a symbol in the imported package \"lib\".\n",
        r#"{"type":"object","properties":{"file":{"type":"string","description":"the absolute path to the file containing the symbol"},"symbol":{"type":"string","description":"the symbol or qualified symbol"}},"required":["file","symbol"],"additionalProperties":false}"#,
        None,
    ),
    entry(
        "go_search",
        "Search for symbols in the Go workspace.\n\nSearch for symbols using case-insensitive fuzzy search, which may match all or\npart of the fully qualified symbol name. For example, the query 'foo' matches\nGo symbols 'Foo', 'fooBar', 'futils.Oboe', 'github.com/foo/bar.Baz'.\n\nResults are limited to 100 symbols.\n",
        r#"{"type":"object","properties":{"query":{"type":"string","description":"the fuzzy search query to use for matching symbols"}},"required":["query"],"additionalProperties":false}"#,
        None,
    ),
    entry(
        "go_file_context",
        "Summarizes a file's cross-file dependencies",
        r#"{"type":"object","properties":{"file":{"type":"string","description":"the absolute path to the file"}},"required":["file"],"additionalProperties":false}"#,
        None,
    ),
    entry(
        "go_vulncheck",
        "Runs a vulnerability check on the Go workspace.\n\n\tThe check is performed on a given package pattern within a specified directory.\n\tIf no directory is provided, it defaults to the workspace root.\n\tIf no pattern is provided, it defaults to \"./...\".",
        r#"{"type":"object","properties":{"dir":{"type":"string","description":"directory to run the vulnerability check within"},"pattern":{"type":"string","description":"package pattern to check"}},"additionalProperties":false}"#,
        Some(
            r#"{"type":"object","properties":{"findings":{"type":["null","array"],"items":{"type":"object","properties":{"id":{"type":"string"},"details":{"type":"string"},"affectedPackages":{"type":["null","array"],"items":{"type":"string"}}},"required":["id","details","affectedPackages"],"additionalProperties":false}},"logs":{"type":"string"}},"additionalProperties":false}"#,
        ),
    ),
    entry(
        "go_file_metadata",
        "Provides metadata about the Go package containing the file",
        r#"{"type":"object","properties":{"file":{"type":"string","description":"the absolute path to the file to describe"}},"required":["file"],"additionalProperties":false}"#,
        None,
    ),
    entry(
        "go_context",
        "Provide context for a region within a Go file",
        r#"{"type":"object","properties":{"file":{"type":"string","description":"the absolute path to the file"}},"required":["file"],"additionalProperties":false}"#,
        None,
    ),
    entry(
        "go_file_diagnostics",
        "Provides diagnostics for a Go file",
        r#"{"type":"object","properties":{"file":{"type":"string","description":"the absolute path to the file to diagnose"}},"required":["file"],"additionalProperties":false}"#,
        None,
    ),
    entry(
        "go_references",
        "Provide the locations of references to a given object",
        r#"{"type":"object","properties":{"location":{"type":"object","properties":{"uri":{"type":"string"},"range":{"type":"object","properties":{"start":{"type":"object","properties":{"line":{"type":"integer","minimum":0,"maximum":4294967295},"character":{"type":"integer","minimum":0,"maximum":4294967295}},"required":["line","character"],"additionalProperties":false},"end":{"type":"object","properties":{"line":{"type":"integer","minimum":0,"maximum":4294967295},"character":{"type":"integer","minimum":0,"maximum":4294967295}},"required":["line","character"],"additionalProperties":false}},"required":["start","end"],"additionalProperties":false}},"required":["uri","range"],"additionalProperties":false}},"required":["location"],"additionalProperties":false}"#,
        None,
    ),
];

/// The tools of a session that starts with the settings `settings`:
/// gopls's `NewServer`.
pub fn enabled(settings: &Settings) -> Vec<Tool> {
    let switched = settings.switches(Switches::MCP_TOOLS);
    let (defaults, others) = TOOLS.split_at(DEFAULTS);
    let on = defaults
        .iter()
        .filter(|tool| switched.get(tool.name) != Some(&false));
    let turned_on = others
        .iter()
        .filter(|tool| switched.get(tool.name) == Some(&true));
    on.chain(turned_on).copied().collect()
}

/// Calls the tool `name` with `arguments`, which fit its schema, and
/// returns its text or the text of its failure.
///
/// # Errors
///
/// The failure of the tool, and the refusal of one not built yet.
pub fn call<W: Write + Send + 'static>(
    server: &mut Server<W>,
    name: &str,
    arguments: &[u8],
) -> Result<String, String> {
    let arguments = json::parse(arguments).unwrap_or_default();
    match name {
        "go_workspace" => Ok(workspace::summary(server, &arguments)),
        "go_search" => search::search(server, &arguments),
        _ => Err(format!("rgopls: the MCP tool {name} is not built yet")),
    }
}
