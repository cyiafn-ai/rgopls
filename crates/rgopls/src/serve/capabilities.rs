//! The result of `initialize`: what the server can do for the editor
//! that asked, and what it is.

use lsptypes::Value;

use super::options::{Ability, Options, is_set};
use crate::settings::{Flag, Settings};
use crate::version;

/// The commands of `workspace/executeCommand`, sorted, as gopls lists
/// its `SupportedCommands`.
pub(super) const COMMANDS: [&str; 50] = [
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

/// The kinds of code action, sorted, as gopls lists them for an editor
/// that can read the list.
const CODE_ACTION_KINDS: [&str; 28] = [
    "gopls.doc.features",
    "gopls.dragonSlayer",
    "quickfix",
    "refactor.extract.constant",
    "refactor.extract.constant-all",
    "refactor.extract.function",
    "refactor.extract.method",
    "refactor.extract.toNewFile",
    "refactor.extract.variable",
    "refactor.extract.variable-all",
    "refactor.inline.call",
    "refactor.inline.variable",
    "refactor.move.moveDeclaration",
    "refactor.move.moveType",
    "refactor.rewrite.changeQuote",
    "refactor.rewrite.fillStruct",
    "refactor.rewrite.fillSwitch",
    "refactor.rewrite.implementInterface",
    "refactor.rewrite.invertIf",
    "refactor.rewrite.joinLines",
    "refactor.rewrite.removeUnusedParam",
    "refactor.rewrite.splitLines",
    "source.assembly",
    "source.doc",
    "source.fixAll",
    "source.freesymbols",
    "source.organizeImports",
    "source.splitPackage",
];

/// The types of semantic token, in the order of their numbers.
pub const TOKEN_TYPES: [&str; 15] = [
    "namespace",
    "type",
    "typeParameter",
    "parameter",
    "property",
    "variable",
    "function",
    "method",
    "macro",
    "keyword",
    "comment",
    "string",
    "number",
    "operator",
    "label",
];

/// The modifiers of a semantic token, in the order of their bits.
pub const TOKEN_MODIFIERS: [&str; 17] = [
    "definition",
    "readonly",
    "defaultLibrary",
    "static",
    "array",
    "bool",
    "chan",
    "format",
    "interface",
    "map",
    "number",
    "pointer",
    "signature",
    "slice",
    "string",
    "struct",
    "shadowing",
];

/// Where an editor lists the kinds of code action it can read. gopls
/// lists its own kinds only for an editor that lists some.
const READS_KINDS: [&str; 6] = [
    "capabilities",
    "textDocument",
    "codeAction",
    "codeActionLiteralSupport",
    "codeActionKind",
    "valueSet",
];

/// Where an editor says that it asks before it renames.
const PREPARES_RENAME: [&str; 4] = ["capabilities", "textDocument", "rename", "prepareSupport"];

/// The capabilities up to the code actions, in the order of the fields
/// of Go's `ServerCapabilities`.
const BEFORE_CODE_ACTIONS: &str = concat!(
    r#"{"capabilities":{"textDocumentSync":{"openClose":true,"change":2,"save":{}},"#,
    r#""completionProvider":{"triggerCharacters":["."]},"hoverProvider":true,"#,
    r#""signatureHelpProvider":{"triggerCharacters":["(",","],"retriggerCharacters":[")"]},"#,
    r#""definitionProvider":true,"typeDefinitionProvider":true,"implementationProvider":true,"#,
    r#""referencesProvider":true,"documentHighlightProvider":true,"documentSymbolProvider":true,"#,
    r#""codeActionProvider":"#,
);

/// The capabilities from the code actions to renaming.
const BEFORE_RENAME: &str = concat!(
    r#","codeLensProvider":{},"documentLinkProvider":{},"#,
    r#""workspaceSymbolProvider":true,"documentFormattingProvider":true,"renameProvider":"#,
);

/// The capabilities from renaming to the list of commands.
const BEFORE_COMMANDS: &str = concat!(
    r#","foldingRangeProvider":true,"selectionRangeProvider":true,"#,
    r#""executeCommandProvider":{"commands":"#,
);

/// The capabilities from the semantic tokens to the diagnostics.
const BEFORE_DIAGNOSTICS: &str = r#""typeHierarchyProvider":true,"inlayHintProvider":{},"#;

/// What gopls says of the diagnostics an editor can ask it for: those
/// of one file may depend on other files, and it has none for a whole
/// workspace.
const DIAGNOSTICS: &str =
    r#""diagnosticProvider":{"interFileDependencies":true,"workspaceDiagnostics":false},"#;

/// The capabilities after the diagnostics.
const AFTER_DIAGNOSTICS: &str = concat!(
    r#""workspace":{"workspaceFolders":{"supported":true,"#,
    r#""changeNotifications":"workspace/didChangeWorkspaceFolders"},"#,
    r#""fileOperations":{"didCreate":{"filters":[{"scheme":"file","pattern":{"glob":"**/*.go"}}]}}},"#,
    r#""experimental":{"interactiveResolveProvider":{"kinds":["command"]}}},"#,
    r#""serverInfo":{"name":"gopls","version":"#,
);

/// Writes `names` as a JSON array of strings.
fn list(out: &mut String, names: &[&str]) {
    out.push('[');
    for (at, name) in names.iter().enumerate() {
        if at > 0 {
            out.push(',');
        }
        json::write_str(out, name);
    }
    out.push(']');
}

/// The result of `initialize`, as JSON text, for the editor that sent
/// `params` and can do what `options` say, with the settings `settings`.
///
/// Three capabilities depend on the editor. One that lists the kinds of
/// code action it can read gets the list of gopls's kinds. One that
/// asks before it renames is told that it may. One that answers
/// `workspace/configuration` is offered semantic tokens, because its
/// settings may turn them on later. Two depend on the settings: the
/// semantic tokens are also offered when they are on now, and
/// diagnostics that the editor asks for when `pullDiagnostics` is.
#[must_use]
pub fn result(params: Option<Value<'_, '_>>, options: &Options, settings: &Settings) -> String {
    let kinds = params.and_then(|params| params.at(&READS_KINDS));
    let mut out = String::with_capacity(8192);
    out.push_str(BEFORE_CODE_ACTIONS);
    if kinds.is_some_and(|kinds| kinds.items().len() > 0) {
        out.push_str(r#"{"codeActionKinds":"#);
        list(&mut out, &CODE_ACTION_KINDS);
        out.push_str(r#","resolveProvider":true}"#);
    } else {
        out.push_str("true");
    }
    out.push_str(BEFORE_RENAME);
    out.push_str(if is_set(params, &PREPARES_RENAME) {
        r#"{"prepareProvider":true}"#
    } else {
        "true"
    });
    out.push_str(BEFORE_COMMANDS);
    list(&mut out, &COMMANDS);
    out.push_str(r#"},"callHierarchyProvider":true,"#);
    if settings.flag(Flag::SEMANTIC_TOKENS) || options.can(Ability::Configuration) {
        out.push_str(r#""semanticTokensProvider":{"legend":{"tokenTypes":"#);
        list(&mut out, &TOKEN_TYPES);
        out.push_str(r#","tokenModifiers":"#);
        list(&mut out, &TOKEN_MODIFIERS);
        out.push_str(r#"},"range":true,"full":true},"#);
    }
    out.push_str(BEFORE_DIAGNOSTICS);
    if settings.flag(Flag::PULL_DIAGNOSTICS) {
        out.push_str(DIAGNOSTICS);
    }
    out.push_str(AFTER_DIAGNOSTICS);
    json::write_str(&mut out, &version::info());
    out.push_str("}}");
    out
}
