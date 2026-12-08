//! Every name gopls takes a setting by, and how it reads the value:
//! the cases of `setOne` in gopls's `internal/settings/settings.go`.

use super::fields::{Choice, Flag, List, Number, Switches, Text};

/// How the value of a setting is read, and where it is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A bool.
    Flag(Flag),
    /// One of the words of the choice, in any case.
    Choice(Choice),
    /// A length of time as Go writes one, such as `"1.5s"`.
    Span(Number),
    /// A whole number.
    Size(Number),
    /// A string.
    Text(Text),
    /// An array of strings.
    List(List),
    /// An object of bools.
    Switches(Switches),
    /// An object of strings, for the environment of the `go` command.
    /// It adds to what is set.
    Env,
    /// An array of directory filters.
    Filters,
    /// An array of strings, or `null` for none.
    Templates,
    /// `false`, `true` or `"gopls"`.
    Links,
    /// An object of bools by the names of the four annotations.
    Annotations,
    /// An object of bools that adds to the code lenses set. Under the
    /// old name, `codelens`, gopls reads it and complains.
    Lenses {
        /// Whether the name is the old one.
        outdated: bool,
    },
    /// A bool, and a note that the setting was given.
    Staticcheck,
    /// Read as the other kind says, and then refused all the same with
    /// this text: gopls takes the value and tells the user not to set it.
    Complains(&'static Self, &'static str),
    /// Not read at all, and refused as deprecated. The text names the
    /// setting to use instead, if there is one.
    Deprecated(&'static str),
    /// Not read at all, and not refused.
    Ignored,
}

/// The text gopls refuses `noSemanticString` with, after reading it.
const NO_STRING: &str = "noSemanticString setting is deprecated, use semanticTokenTypes instead (though you can continue to apply them for the time being).";
/// The text gopls refuses `noSemanticNumber` with, after reading it.
const NO_NUMBER: &str = "noSemanticNumber setting is deprecated, use semanticTokenTypes instead (though you can continue to apply them for the time being).";

/// The settings by name, in the order of gopls's source.
pub(super) const SETTINGS: [(&str, Kind); 81] = [
    ("env", Kind::Env),
    ("buildFlags", Kind::List(List::BUILD_FLAGS)),
    ("directoryFilters", Kind::Filters),
    ("workspaceFiles", Kind::List(List::WORKSPACE_FILES)),
    (
        "completionDocumentation",
        Kind::Flag(Flag::COMPLETION_DOCUMENTATION),
    ),
    ("usePlaceholders", Kind::Flag(Flag::USE_PLACEHOLDERS)),
    ("deepCompletion", Kind::Flag(Flag::DEEP_COMPLETION)),
    ("completeUnimported", Kind::Flag(Flag::COMPLETE_UNIMPORTED)),
    ("completionBudget", Kind::Span(Number::COMPLETION_BUDGET)),
    (
        "importsSource",
        Kind::Complains(
            &Kind::Choice(Choice::IMPORTS_SOURCE),
            "importsSource is deprecated as it is no longer needed",
        ),
    ),
    ("matcher", Kind::Choice(Choice::MATCHER)),
    ("symbolMatcher", Kind::Choice(Choice::SYMBOL_MATCHER)),
    ("symbolStyle", Kind::Choice(Choice::SYMBOL_STYLE)),
    ("symbolScope", Kind::Choice(Choice::SYMBOL_SCOPE)),
    ("hoverKind", Kind::Choice(Choice::HOVER_KIND)),
    ("linkTarget", Kind::Text(Text::LINK_TARGET)),
    ("linksInHover", Kind::Links),
    ("importShortcut", Kind::Choice(Choice::IMPORT_SHORTCUT)),
    ("analyses", Kind::Switches(Switches::ANALYSES)),
    ("hints", Kind::Switches(Switches::HINTS)),
    ("annotations", Kind::Annotations),
    ("vulncheck", Kind::Choice(Choice::VULNCHECK)),
    ("codelenses", Kind::Lenses { outdated: false }),
    ("codelens", Kind::Lenses { outdated: true }),
    ("staticcheck", Kind::Staticcheck),
    ("local", Kind::Text(Text::LOCAL)),
    (
        "maxFileCacheBytes",
        Kind::Size(Number::MAX_FILE_CACHE_BYTES),
    ),
    ("memoryLimit", Kind::Size(Number::MEMORY_LIMIT)),
    ("verboseOutput", Kind::Flag(Flag::VERBOSE_OUTPUT)),
    (
        "verboseWorkDoneProgress",
        Kind::Flag(Flag::VERBOSE_WORK_DONE_PROGRESS),
    ),
    ("showBugReports", Kind::Flag(Flag::SHOW_BUG_REPORTS)),
    ("gofumpt", Kind::Flag(Flag::GOFUMPT)),
    (
        "completeFunctionCalls",
        Kind::Flag(Flag::COMPLETE_FUNCTION_CALLS),
    ),
    ("semanticTokens", Kind::Flag(Flag::SEMANTIC_TOKENS)),
    (
        "noSemanticString",
        Kind::Complains(&Kind::Flag(Flag::NO_SEMANTIC_STRING), NO_STRING),
    ),
    (
        "noSemanticNumber",
        Kind::Complains(&Kind::Flag(Flag::NO_SEMANTIC_NUMBER), NO_NUMBER),
    ),
    (
        "semanticTokenTypes",
        Kind::Switches(Switches::SEMANTIC_TOKEN_TYPES),
    ),
    (
        "semanticTokenModifiers",
        Kind::Switches(Switches::SEMANTIC_TOKEN_MODIFIERS),
    ),
    ("newGoFileHeader", Kind::Flag(Flag::NEW_GO_FILE_HEADER)),
    (
        "expandWorkspaceToModule",
        Kind::Flag(Flag::EXPAND_WORKSPACE_TO_MODULE),
    ),
    (
        "experimentalPostfixCompletions",
        Kind::Flag(Flag::EXPERIMENTAL_POSTFIX_COMPLETIONS),
    ),
    ("templateExtensions", Kind::Templates),
    ("diagnosticsDelay", Kind::Span(Number::DIAGNOSTICS_DELAY)),
    (
        "diagnosticsTrigger",
        Kind::Choice(Choice::DIAGNOSTICS_TRIGGER),
    ),
    (
        "analysisProgressReporting",
        Kind::Flag(Flag::ANALYSIS_PROGRESS_REPORTING),
    ),
    ("standaloneTags", Kind::List(List::STANDALONE_TAGS)),
    (
        "subdirWatchPatterns",
        Kind::Choice(Choice::SUBDIR_WATCH_PATTERNS),
    ),
    (
        "reportAnalysisProgressAfter",
        Kind::Span(Number::REPORT_ANALYSIS_PROGRESS_AFTER),
    ),
    ("telemetryPrompt", Kind::Flag(Flag::TELEMETRY_PROMPT)),
    ("linkifyShowMessage", Kind::Flag(Flag::LINKIFY_SHOW_MESSAGE)),
    (
        "includeReplaceInWorkspace",
        Kind::Flag(Flag::INCLUDE_REPLACE_IN_WORKSPACE),
    ),
    ("zeroConfig", Kind::Flag(Flag::ZERO_CONFIG)),
    ("pullDiagnostics", Kind::Flag(Flag::PULL_DIAGNOSTICS)),
    ("mcpTools", Kind::Switches(Switches::MCP_TOOLS)),
    (
        "renameMovesSubpackages",
        Kind::Flag(Flag::RENAME_MOVES_SUBPACKAGES),
    ),
    ("fileWatcher", Kind::Choice(Choice::FILE_WATCHER)),
    ("moveType", Kind::Flag(Flag::MOVE_TYPE)),
    ("moveDeclaration", Kind::Flag(Flag::MOVE_DECLARATION)),
    ("experimentalDisabledAnalyses", Kind::Deprecated("analyses")),
    ("disableDeepCompletion", Kind::Deprecated("deepCompletion")),
    ("disableFuzzyMatching", Kind::Deprecated("fuzzyMatching")),
    (
        "wantCompletionDocumentation",
        Kind::Deprecated("completionDocumentation"),
    ),
    (
        "wantUnimportedCompletions",
        Kind::Deprecated("completeUnimported"),
    ),
    ("fuzzyMatching", Kind::Deprecated("matcher")),
    ("caseSensitiveCompletion", Kind::Deprecated("matcher")),
    (
        "experimentalDiagnosticsDelay",
        Kind::Deprecated("diagnosticsDelay"),
    ),
    ("allowImplicitNetworkAccess", Kind::Deprecated("")),
    ("memoryMode", Kind::Deprecated("")),
    ("tempModFile", Kind::Deprecated("")),
    ("experimentalWorkspaceModule", Kind::Deprecated("")),
    ("experimentalTemplateSupport", Kind::Deprecated("")),
    ("experimentalWatchedFileDelay", Kind::Deprecated("")),
    ("experimentalPackageCacheKey", Kind::Deprecated("")),
    ("allowModfileModifications", Kind::Deprecated("")),
    ("allExperiments", Kind::Ignored),
    ("experimentalUseInvalidMetadata", Kind::Deprecated("")),
    ("newDiff", Kind::Deprecated("")),
    ("wantSuggestedFixes", Kind::Deprecated("")),
    ("noIncrementalSync", Kind::Deprecated("")),
    ("watchFileChanges", Kind::Deprecated("")),
    ("go-diff", Kind::Deprecated("")),
];

/// How gopls reads the setting `name`, spelled exactly so, or nothing
/// when it has no such setting.
#[must_use]
pub fn find(name: &str) -> Option<Kind> {
    let mut settings = SETTINGS.iter();
    settings.find_map(|&(known, kind)| (known == name).then_some(kind))
}
