//! The result of `initialize`: what the server can do, and what it is.

use super::version;

/// The commands of `workspace/executeCommand`, sorted, as gopls lists
/// its `SupportedCommands`.
const COMMANDS: [&str; 50] = [
    "gopls.add_dependency",
    "gopls.add_import",
    "gopls.add_telemetry_counters",
    "gopls.add_test",
    "gopls.apply_fix",
    "gopls.assembly",
    "gopls.change_signature",
    "gopls.check_upgrades",
    "gopls.client_open_url",
    "gopls.diagnose_files",
    "gopls.doc",
    "gopls.dragon_slayer",
    "gopls.edit_go_directive",
    "gopls.extract_to_new_file",
    "gopls.fetch_vulncheck_result",
    "gopls.free_symbols",
    "gopls.gc_details",
    "gopls.generate",
    "gopls.go_get_package",
    "gopls.implement_interface",
    "gopls.list_imports",
    "gopls.list_known_packages",
    "gopls.lsp",
    "gopls.maybe_prompt_for_telemetry",
    "gopls.mem_stats",
    "gopls.modify_tags",
    "gopls.modules",
    "gopls.move_declaration",
    "gopls.move_type",
    "gopls.package_symbols",
    "gopls.packages",
    "gopls.regenerate_cgo",
    "gopls.remove_dependency",
    "gopls.reset_go_mod_diagnostics",
    "gopls.resolve_target",
    "gopls.run_go_work_command",
    "gopls.run_govulncheck",
    "gopls.run_tests",
    "gopls.scan_imports",
    "gopls.split_package",
    "gopls.start_debugging",
    "gopls.start_profile",
    "gopls.stop_profile",
    "gopls.tidy",
    "gopls.update_go_sum",
    "gopls.upgrade_dependency",
    "gopls.vendor",
    "gopls.views",
    "gopls.vulncheck",
    "gopls.workspace_stats",
];

/// The capabilities up to the list of commands, in the order of the
/// fields of Go's `ServerCapabilities`.
const BEFORE_COMMANDS: &str = concat!(
    r#"{"capabilities":{"textDocumentSync":{"openClose":true,"change":2,"save":{}},"#,
    r#""completionProvider":{"triggerCharacters":["."]},"hoverProvider":true,"#,
    r#""signatureHelpProvider":{"triggerCharacters":["(",","],"retriggerCharacters":[")"]},"#,
    r#""definitionProvider":true,"typeDefinitionProvider":true,"implementationProvider":true,"#,
    r#""referencesProvider":true,"documentHighlightProvider":true,"documentSymbolProvider":true,"#,
    r#""codeActionProvider":true,"codeLensProvider":{},"documentLinkProvider":{},"#,
    r#""workspaceSymbolProvider":true,"documentFormattingProvider":true,"renameProvider":true,"#,
    r#""foldingRangeProvider":true,"selectionRangeProvider":true,"#,
    r#""executeCommandProvider":{"commands":["#,
);

/// The capabilities after the list of commands.
const AFTER_COMMANDS: &str = concat!(
    r#"]},"callHierarchyProvider":true,"typeHierarchyProvider":true,"inlayHintProvider":{},"#,
    r#""workspace":{"workspaceFolders":{"supported":true,"#,
    r#""changeNotifications":"workspace/didChangeWorkspaceFolders"},"#,
    r#""fileOperations":{"didCreate":{"filters":[{"scheme":"file","pattern":{"glob":"**/*.go"}}]}}},"#,
    r#""experimental":{"interactiveResolveProvider":{"kinds":["command"]}}},"#,
    r#""serverInfo":{"name":"gopls","version":"#,
);

/// The result of `initialize` for an editor that announced no
/// capabilities, as JSON text.
#[must_use]
pub fn result() -> String {
    let mut out = String::with_capacity(8192);
    out.push_str(BEFORE_COMMANDS);
    for (at, command) in COMMANDS.iter().enumerate() {
        if at > 0 {
            out.push(',');
        }
        json::write_str(&mut out, command);
    }
    out.push_str(AFTER_COMMANDS);
    json::write_str(&mut out, &version::info());
    out.push_str("}}");
    out
}
