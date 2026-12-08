//! What the editor tells the server about itself: upstream's
//! `EditorConfig`, `makeSettings` and `clientCapabilities`.

use std::time::Duration;

use json::{Object, Value};

use crate::fault::EditorError;
use crate::sandbox::{Sandbox, Variable};

/// How a test wants its editor.
#[derive(Clone, Copy, Debug)]
pub struct Config<'a> {
    /// The settings of the server: an object, or null for none.
    pub settings: &'a Value<'a>,
    /// JSON that is laid over the capabilities the editor has by default.
    pub capabilities: Option<&'a [u8]>,
    /// Variables that are laid over the Go environment of the sandbox.
    pub env: &'a [Variable],
    /// How long the editor waits for the server before it gives up.
    pub timeout: Duration,
}

/// What a variable of the environment writes for the working directory.
const WORKDIR: &str = "$SANDBOX_WORKDIR";

/// The settings the editor gives the server, at initialization and when
/// the server asks for its configuration.
pub fn settings(sandbox: &Sandbox, config: &Config<'_>) -> Result<Value<'static>, EditorError> {
    let workdir = sandbox.workdir().to_string_lossy();
    let mut env = Object::new();
    for variable in sandbox.go_env().iter().chain(config.env) {
        let value = variable.value.replace(WORKDIR, &workdir);
        env.insert(variable.name.clone(), Value::from(value));
    }
    let mut settings = Object::new();
    settings.insert("env", Value::from(env));
    // Verbose progress is how a test knows that the server is done with a
    // change, and a budget would make slow completions flaky.
    settings.insert("verboseWorkDoneProgress", Value::from(true));
    settings.insert("completionBudget", Value::from("0s"));
    let given = config.settings.as_object();
    for (key, value) in given.into_iter().flat_map(Object::iter) {
        if key == "env" {
            return Err(EditorError::EnvInSettings);
        }
        settings.insert(key.to_owned(), value.clone().into_owned());
    }
    Ok(Value::from(settings))
}

/// What the test editor can do, as upstream's says it.
const CAPABILITIES: &str = r#"{
"workspace": {
    "workspaceEdit": {"resourceOperations": ["rename"]},
    "didChangeConfiguration": {},
    "didChangeWatchedFiles": {"dynamicRegistration": true},
    "configuration": true
},
"textDocument": {
    "completion": {"completionItem": {
        "snippetSupport": true,
        "tagSupport": {"valueSet": [1]},
        "insertReplaceSupport": true
    }},
    "documentSymbol": {"hierarchicalDocumentSymbolSupport": true},
    "codeAction": {
        "codeActionLiteralSupport": {"codeActionKind": {"valueSet": [""]}},
        "dataSupport": true,
        "resolveSupport": {"properties": ["edit"]}
    },
    "publishDiagnostics": {},
    "semanticTokens": {
        "dynamicRegistration": true,
        "requests": {"full": true},
        "tokenTypes": [
            "namespace", "type", "class", "enum", "interface", "struct",
            "typeParameter", "parameter", "variable", "property", "enumMember",
            "event", "function", "method", "macro", "keyword", "modifier",
            "comment", "string", "number", "regexp", "operator", "label"
        ],
        "tokenModifiers": [
            "declaration", "definition", "readonly", "static", "deprecated",
            "abstract", "async", "modification", "documentation",
            "defaultLibrary", "interface", "struct", "signature", "pointer",
            "array", "map", "slice", "chan", "string", "shadowing", "number",
            "bool", "invalid", "format"
        ],
        "formats": null
    }
},
"window": {"workDoneProgress": true, "showDocument": {"support": true}}
}"#;

/// The capabilities the editor announces: its own with `overlay`, the
/// `capabilities.json` of a test, laid over them.
pub fn capabilities(overlay: Option<&[u8]>) -> Result<Value<'static>, EditorError> {
    let mut capabilities = json::parse(CAPABILITIES.as_bytes()).map_err(EditorError::Json)?;
    if let Some(overlay) = overlay {
        let overlay = json::parse(overlay).map_err(EditorError::Json)?;
        lay_over(&mut capabilities, overlay);
        write_range_limit(&mut capabilities);
    }
    Ok(capabilities.into_owned())
}

/// Whether `capabilities` say that the editor asks for the edit of a code
/// action that comes without one.
pub fn resolves_edits(capabilities: &Value<'_>) -> bool {
    let path = ["textDocument", "codeAction", "resolveSupport", "properties"];
    let resolved = path.iter().try_fold(capabilities, |at, key| at.get(key));
    let resolved = resolved.and_then(Value::as_array).unwrap_or_default();
    resolved.iter().any(|name| name.as_str() == Some("edit"))
}

/// Gives `textDocument.foldingRange` its `rangeLimit`. Go writes that
/// member even when it is zero, and it is the only such member that the
/// capabilities of a vendored test reach.
fn write_range_limit(capabilities: &mut Value<'_>) {
    let documents = capabilities
        .as_object_mut()
        .and_then(|all| all.get_mut("textDocument"));
    let folding = documents.and_then(|documents| {
        let folding = documents.as_object_mut()?.get_mut("foldingRange")?;
        folding.as_object_mut()
    });
    if let Some(folding) = folding.filter(|folding| folding.get("rangeLimit").is_none()) {
        folding.insert("rangeLimit", Value::from(0));
    }
}

/// Lays `over` over `base` as Go's `json.Unmarshal` fills a struct that
/// already has values: an object is merged member by member, and anything
/// else replaces what was there. `false` and `null` take a member away,
/// because Go leaves a field with such a value out when it writes the
/// struct again.
fn lay_over<'a>(base: &mut Value<'a>, over: Value<'a>) {
    let (Some(members), Value::Object(over)) = (base.as_object_mut(), &over) else {
        *base = over;
        return;
    };
    for (key, value) in over.iter() {
        if matches!(value, Value::Null | Value::Bool(false)) {
            members.remove(key);
            continue;
        }
        match members.get_mut(key) {
            Some(existing) => lay_over(existing, value.clone()),
            None => members.insert(key.to_owned(), value.clone()),
        }
    }
}
