//! What the server knows about the editor it talks to. gopls's
//! `settings.Options`, of which this keeps what the server acts on.

use lsptypes::Value;

use super::capabilities::{TOKEN_MODIFIERS, TOKEN_TYPES};

/// Where an editor announces `snippetSupport` for completion items.
const SNIPPETS: &[&str] = &[
    "capabilities",
    "textDocument",
    "completion",
    "completionItem",
    "snippetSupport",
];

/// Where an editor announces `insertReplaceSupport` for completion items.
const INSERT_REPLACE: &[&str] = &[
    "capabilities",
    "textDocument",
    "completion",
    "completionItem",
    "insertReplaceSupport",
];

/// Where an editor announces `labelDetailsSupport` for completion items.
const LABEL_DETAILS: &[&str] = &[
    "capabilities",
    "textDocument",
    "completion",
    "completionItem",
    "labelDetailsSupport",
];

/// Where an editor announces `deprecatedSupport` for completion items.
const COMPLETION_DEPRECATED: &[&str] = &[
    "capabilities",
    "textDocument",
    "completion",
    "completionItem",
    "deprecatedSupport",
];

/// Where an editor lists the tags of completion items it takes.
const COMPLETION_TAGS: &[&str] = &[
    "capabilities",
    "textDocument",
    "completion",
    "completionItem",
    "tagSupport",
    "valueSet",
];

/// One thing an editor can do, of those the server acts on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ability {
    /// It answers `workspace/configuration`.
    Configuration,
    /// It lets the server register for changes to its settings.
    DynamicConfiguration,
    /// It lets the server register for changes to files.
    DynamicWatchedFiles,
    /// It makes tokens for work the server reports on, and shows what
    /// is reported under them.
    WorkDoneProgress,
    /// It takes a pattern of files to watch that starts at a
    /// directory of its own.
    RelativePatterns,
    /// It folds whole lines only, and no part of one.
    LineFoldingOnly,
    /// It shows the symbols of a file as a tree.
    HierarchicalSymbols,
    /// It shows the other places a diagnostic is about.
    RelatedInformation,
    /// It renames files that an edit of the workspace asks it to.
    RenameFiles,
    /// It asks for the edits of a code action when it applies one:
    /// gopls's `CodeActionResolveOptions` holds `edit`.
    ResolveEdits,
    /// It asks the user questions for a command: gopls's
    /// `SupportedInteractiveInputTypes` holds a kind.
    Dialogs,
    /// It takes completions as snippets: gopls's `InsertTextFormat`.
    Snippets,
    /// It takes completions that insert or replace:
    /// `CompletionInsertReplaceSupported`.
    InsertReplace,
    /// It shows the parts of the label of a completion:
    /// `CompletionLabelDetailsSupported`.
    LabelDetails,
    /// It marks completions with tags: `CompletionTags`.
    CompletionTags,
    /// It marks completions deprecated, and takes no tags:
    /// `CompletionDeprecated`.
    CompletionDeprecated,
}

impl Ability {
    /// Every ability.
    const ALL: [Self; 16] = [
        Self::Configuration,
        Self::DynamicConfiguration,
        Self::DynamicWatchedFiles,
        Self::WorkDoneProgress,
        Self::RelativePatterns,
        Self::LineFoldingOnly,
        Self::HierarchicalSymbols,
        Self::RelatedInformation,
        Self::RenameFiles,
        Self::ResolveEdits,
        Self::Dialogs,
        Self::Snippets,
        Self::InsertReplace,
        Self::LabelDetails,
        Self::CompletionTags,
        Self::CompletionDeprecated,
    ];

    /// Where the parameters of `initialize` announce the ability.
    const fn path(self) -> &'static [&'static str] {
        match self {
            Self::Configuration => &["capabilities", "workspace", "configuration"],
            Self::DynamicConfiguration => &[
                "capabilities",
                "workspace",
                "didChangeConfiguration",
                "dynamicRegistration",
            ],
            Self::DynamicWatchedFiles => &[
                "capabilities",
                "workspace",
                "didChangeWatchedFiles",
                "dynamicRegistration",
            ],
            Self::WorkDoneProgress => &["capabilities", "window", "workDoneProgress"],
            Self::RelativePatterns => &[
                "capabilities",
                "workspace",
                "didChangeWatchedFiles",
                "relativePatternSupport",
            ],
            Self::LineFoldingOnly => &[
                "capabilities",
                "textDocument",
                "foldingRange",
                "lineFoldingOnly",
            ],
            Self::HierarchicalSymbols => &[
                "capabilities",
                "textDocument",
                "documentSymbol",
                "hierarchicalDocumentSymbolSupport",
            ],
            Self::RelatedInformation => &[
                "capabilities",
                "textDocument",
                "publishDiagnostics",
                "relatedInformation",
            ],
            Self::RenameFiles => &[
                "capabilities",
                "workspace",
                "workspaceEdit",
                "resourceOperations",
            ],
            Self::ResolveEdits => &[
                "capabilities",
                "textDocument",
                "codeAction",
                "resolveSupport",
                "properties",
            ],
            Self::Dialogs => &["capabilities", "experimental"],
            Self::Snippets => SNIPPETS,
            Self::InsertReplace => INSERT_REPLACE,
            Self::LabelDetails => LABEL_DETAILS,
            Self::CompletionTags => COMPLETION_TAGS,
            Self::CompletionDeprecated => COMPLETION_DEPRECATED,
        }
    }

    /// Whether the parameters `params` of `initialize` announce the
    /// ability: a bool that is set, or a list that holds `rename` for
    /// the operations on files, `edit` for the resolved properties of
    /// an editor that keeps data, and a string for the kinds of input.
    fn announced(self, params: Option<Value<'_, '_>>) -> bool {
        let listed = params.and_then(|params| params.at(self.path()));
        let holds = |word: &str| {
            listed.is_some_and(|listed| listed.items().any(|item| item.text() == word))
        };
        match self {
            Self::RenameFiles => holds("rename"),
            Self::ResolveEdits => {
                holds("edit")
                    && is_set(
                        params,
                        &["capabilities", "textDocument", "codeAction", "dataSupport"],
                    )
            }
            Self::Dialogs => listed.and_then(Value::raw).is_some_and(asks),
            Self::CompletionTags => listed.is_some_and(|listed| !listed.is_nil()),
            Self::CompletionDeprecated => {
                !Self::CompletionTags.announced(params) && is_set(params, self.path())
            }
            Self::Configuration
            | Self::DynamicConfiguration
            | Self::DynamicWatchedFiles
            | Self::WorkDoneProgress
            | Self::RelativePatterns
            | Self::LineFoldingOnly
            | Self::HierarchicalSymbols
            | Self::RelatedInformation
            | Self::Snippets
            | Self::InsertReplace
            | Self::LabelDetails => is_set(params, self.path()),
        }
    }

    /// The bit of the ability in [`Options`].
    const fn bit(self) -> u32 {
        match self {
            Self::Configuration => 1,
            Self::DynamicConfiguration => 2,
            Self::DynamicWatchedFiles => 4,
            Self::WorkDoneProgress => 8,
            Self::RelativePatterns => 16,
            Self::LineFoldingOnly => 32,
            Self::HierarchicalSymbols => 64,
            Self::RelatedInformation => 128,
            Self::RenameFiles => 256,
            Self::ResolveEdits => 512,
            Self::Dialogs => 1024,
            Self::Snippets => 1 << 11,
            Self::InsertReplace => 1 << 12,
            Self::LabelDetails => 1 << 13,
            Self::CompletionTags => 1 << 14,
            Self::CompletionDeprecated => 1 << 15,
        }
    }
}

/// Whether the experimental capabilities `raw` list a kind of input
/// for `interactiveResolve`, which gopls takes for questions it can ask.
fn asks(raw: &[u8]) -> bool {
    let Ok(json::Value::Object(experimental)) = json::parse(raw) else {
        return false;
    };
    let Some(json::Value::Object(interactive)) = experimental.get("interactiveResolve") else {
        return false;
    };
    let Some(json::Value::Array(kinds)) = interactive.get("inputTypes") else {
        return false;
    };
    kinds
        .iter()
        .any(|kind| matches!(kind, json::Value::String(_)))
}

/// What the editor can do. gopls's `ClientOptions`, and what its
/// `progress.Tracker` knows of the editor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Options {
    /// The bits of its abilities.
    abilities: u32,
    /// The format it named first for what a hover shows, if it named
    /// any: gopls's `PreferredContentFormat`.
    markup: Option<Box<str>>,
    /// The kinds of semantic token it takes, as bits by their place in
    /// [`TOKEN_TYPES`]: gopls's `SemanticTypes`.
    token_kinds: u32,
    /// The modifiers of semantic tokens it takes, as bits by their
    /// place in [`TOKEN_MODIFIERS`]: gopls's `SemanticMods`.
    token_modifiers: u32,
}

/// Where the parameters of `initialize` list the formats an editor
/// shows a hover in.
const HOVER_FORMATS: [&str; 4] = ["capabilities", "textDocument", "hover", "contentFormat"];

/// Where the parameters of `initialize` list the kinds of semantic
/// token an editor takes.
const TOKEN_KINDS: [&str; 4] = [
    "capabilities",
    "textDocument",
    "semanticTokens",
    "tokenTypes",
];

/// Where they list the modifiers of semantic tokens it takes.
const TOKEN_MODS: [&str; 4] = [
    "capabilities",
    "textDocument",
    "semanticTokens",
    "tokenModifiers",
];

/// The names of the list at `path` in the parameters `params` that
/// `legend` holds, as bits by their place there.
fn legend_bits(params: Option<Value<'_, '_>>, path: &[&str], legend: &[&str]) -> u32 {
    let listed = params.and_then(|params| params.at(path));
    let places = listed
        .into_iter()
        .flat_map(Value::items)
        .filter_map(|item| legend.iter().position(|name| *name == item.text()));
    places.fold(0, |bits, place| bits | 1 << place)
}

impl Options {
    /// gopls's defaults, which hold until `initialize`: an editor that
    /// answers, lets the server register and shows symbols as a tree,
    /// and no more. Progress is
    /// not among gopls's options: its `progress.Tracker` keeps it, and
    /// takes it for missing until an `initialize` says otherwise.
    pub const DEFAULT: Self = Self {
        abilities: Ability::Configuration.bit()
            | Ability::DynamicConfiguration.bit()
            | Ability::DynamicWatchedFiles.bit()
            | Ability::HierarchicalSymbols.bit(),
        markup: None,
        token_kinds: 0,
        token_modifiers: 0,
    };

    /// What the editor that sent `params` with its `initialize` can do.
    /// gopls's `ForClientCapabilities`.
    #[must_use]
    pub fn of(params: Option<Value<'_, '_>>) -> Self {
        let announced = Ability::ALL
            .into_iter()
            .filter(|ability| ability.announced(params));
        let formats = params.and_then(|params| params.at(&HOVER_FORMATS));
        let first = formats.and_then(|formats| formats.items().next());
        Self {
            abilities: announced.fold(0, |bits, ability| bits | ability.bit()),
            markup: first.map(|first| first.text().into()),
            token_kinds: legend_bits(params, &TOKEN_KINDS, &TOKEN_TYPES),
            token_modifiers: legend_bits(params, &TOKEN_MODS, &TOKEN_MODIFIERS),
        }
    }

    /// The format of what a hover shows: the one the editor named
    /// first, or Markdown, which gopls takes for one that named none.
    #[must_use]
    pub fn markup(&self) -> &str {
        self.markup.as_deref().unwrap_or("markdown")
    }

    /// The kinds of semantic token the editor takes and their
    /// modifiers, as bits by their places in the legend.
    #[must_use]
    pub const fn semantic_tokens(&self) -> (u32, u32) {
        (self.token_kinds, self.token_modifiers)
    }

    /// Whether the editor can do what `ability` names.
    #[must_use]
    pub const fn can(&self, ability: Ability) -> bool {
        self.abilities & ability.bit() != 0
    }
}

/// Whether the parameters `params` have the bool at `path` set. Without
/// parameters nothing is set.
#[must_use]
pub fn is_set(params: Option<Value<'_, '_>>, path: &[&str]) -> bool {
    params
        .and_then(|params| params.at(path))
        .is_some_and(Value::bool)
}
