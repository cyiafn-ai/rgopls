//! The names of the values that settings set, by kind, and what each
//! is before anything is set: gopls's `DefaultOptions`.

/// A setting that is on or off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Flag(u8);

impl Flag {
    /// `analysisProgressReporting`.
    pub const ANALYSIS_PROGRESS_REPORTING: Self = Self(0);
    /// `completeFunctionCalls`.
    pub const COMPLETE_FUNCTION_CALLS: Self = Self(1);
    /// `completeUnimported`.
    pub const COMPLETE_UNIMPORTED: Self = Self(2);
    /// `completionDocumentation`.
    pub const COMPLETION_DOCUMENTATION: Self = Self(3);
    /// `deepCompletion`.
    pub const DEEP_COMPLETION: Self = Self(4);
    /// `expandWorkspaceToModule`.
    pub const EXPAND_WORKSPACE_TO_MODULE: Self = Self(5);
    /// `experimentalPostfixCompletions`.
    pub const EXPERIMENTAL_POSTFIX_COMPLETIONS: Self = Self(6);
    /// `newGoFileHeader`.
    pub const NEW_GO_FILE_HEADER: Self = Self(7);
    /// `zeroConfig`.
    pub const ZERO_CONFIG: Self = Self(8);
    /// `gofumpt`.
    pub const GOFUMPT: Self = Self(9);
    /// `includeReplaceInWorkspace`.
    pub const INCLUDE_REPLACE_IN_WORKSPACE: Self = Self(10);
    /// `linkifyShowMessage`.
    pub const LINKIFY_SHOW_MESSAGE: Self = Self(11);
    /// `moveDeclaration`.
    pub const MOVE_DECLARATION: Self = Self(12);
    /// `moveType`.
    pub const MOVE_TYPE: Self = Self(13);
    /// `noSemanticNumber`.
    pub const NO_SEMANTIC_NUMBER: Self = Self(14);
    /// `noSemanticString`.
    pub const NO_SEMANTIC_STRING: Self = Self(15);
    /// `pullDiagnostics`.
    pub const PULL_DIAGNOSTICS: Self = Self(16);
    /// `renameMovesSubpackages`.
    pub const RENAME_MOVES_SUBPACKAGES: Self = Self(17);
    /// `semanticTokens`.
    pub const SEMANTIC_TOKENS: Self = Self(18);
    /// `showBugReports`.
    pub const SHOW_BUG_REPORTS: Self = Self(19);
    /// `staticcheck`.
    pub const STATICCHECK: Self = Self(20);
    /// Whether `staticcheck` was given at all, with a value that fits
    /// or not. gopls's `StaticcheckProvided`.
    pub const STATICCHECK_PROVIDED: Self = Self(21);
    /// `telemetryPrompt`.
    pub const TELEMETRY_PROMPT: Self = Self(22);
    /// `usePlaceholders`.
    pub const USE_PLACEHOLDERS: Self = Self(23);
    /// `verboseOutput`.
    pub const VERBOSE_OUTPUT: Self = Self(24);
    /// `verboseWorkDoneProgress`.
    pub const VERBOSE_WORK_DONE_PROGRESS: Self = Self(25);

    /// The flags that are on before anything is set: the first nine.
    pub(super) const AT_FIRST: u32 = (1 << 9) - 1;

    /// The bit of the flag among the flags.
    pub(super) const fn bit(self) -> u32 {
        1 << self.0
    }
}

/// A setting that is one of a few words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choice(u8);

impl Choice {
    /// `diagnosticsTrigger`.
    pub const DIAGNOSTICS_TRIGGER: Self = Self(0);
    /// `fileWatcher`.
    pub const FILE_WATCHER: Self = Self(1);
    /// `hoverKind`.
    pub const HOVER_KIND: Self = Self(2);
    /// `importShortcut`.
    pub const IMPORT_SHORTCUT: Self = Self(3);
    /// `importsSource`.
    pub const IMPORTS_SOURCE: Self = Self(4);
    /// `matcher`.
    pub const MATCHER: Self = Self(5);
    /// `subdirWatchPatterns`.
    pub const SUBDIR_WATCH_PATTERNS: Self = Self(6);
    /// `symbolMatcher`.
    pub const SYMBOL_MATCHER: Self = Self(7);
    /// `symbolScope`.
    pub const SYMBOL_SCOPE: Self = Self(8);
    /// `symbolStyle`.
    pub const SYMBOL_STYLE: Self = Self(9);
    /// `vulncheck`.
    pub const VULNCHECK: Self = Self(10);

    /// The words of each choice as gopls spells them. The first is the
    /// one that holds before anything is set.
    const WORDS: [&'static [&'static str]; 11] = [
        &["Edit", "Save"],
        &["off", "fsnotify", "poll"],
        &[
            "FullDocumentation",
            "NoDocumentation",
            "SingleLine",
            "SynopsisDocumentation",
            "Structured",
        ],
        &["Both", "Link", "Definition"],
        &["gopls", "off", "goimports"],
        &["Fuzzy", "CaseSensitive", "CaseInsensitive"],
        &["auto", "on", "off"],
        &["FastFuzzy", "Fuzzy", "CaseInsensitive", "CaseSensitive"],
        &["all", "workspace"],
        &["Dynamic", "Full", "Package"],
        &["Prompt", "Off", "Imports"],
    ];

    /// The word of every choice before anything is set.
    pub(super) fn at_first() -> [&'static str; 11] {
        Self::WORDS.map(|words| words.first().copied().unwrap_or_default())
    }

    /// The words the choice is among.
    #[must_use]
    pub fn words(self) -> &'static [&'static str] {
        let words = Self::WORDS.get(usize::from(self.0));
        words.copied().unwrap_or_default()
    }

    /// The place of the choice among the choices.
    pub(super) fn place(self) -> usize {
        usize::from(self.0)
    }
}

/// A setting that is a number: a length of time in nanoseconds, or a
/// size in bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Number(u8);

impl Number {
    /// `completionBudget`, a time.
    pub const COMPLETION_BUDGET: Self = Self(0);
    /// `diagnosticsDelay`, a time.
    pub const DIAGNOSTICS_DELAY: Self = Self(1);
    /// `reportAnalysisProgressAfter`, a time.
    pub const REPORT_ANALYSIS_PROGRESS_AFTER: Self = Self(2);
    /// `maxFileCacheBytes`, a size.
    pub const MAX_FILE_CACHE_BYTES: Self = Self(3);
    /// `memoryLimit`, a size.
    pub const MEMORY_LIMIT: Self = Self(4);

    /// Every number before anything is set: 100 ms, a second, five
    /// seconds, and no limits.
    pub(super) const AT_FIRST: [i64; 5] = [100_000_000, 1_000_000_000, 5_000_000_000, 0, 0];

    /// The place of the number among the numbers.
    pub(super) fn place(self) -> usize {
        usize::from(self.0)
    }
}

/// A setting that is a text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Text(u8);

impl Text {
    /// `linkTarget`.
    pub const LINK_TARGET: Self = Self(0);
    /// `local`.
    pub const LOCAL: Self = Self(1);

    /// Every text before anything is set.
    pub(super) const AT_FIRST: [&'static str; 2] = ["pkg.go.dev", ""];

    /// The place of the text among the texts.
    pub(super) fn place(self) -> usize {
        usize::from(self.0)
    }
}

/// A setting that is a list of texts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct List(u8);

impl List {
    /// `buildFlags`.
    pub const BUILD_FLAGS: Self = Self(0);
    /// `directoryFilters`, each with its `+` or `-` and no `/` at the
    /// end.
    pub const DIRECTORY_FILTERS: Self = Self(1);
    /// `standaloneTags`.
    pub const STANDALONE_TAGS: Self = Self(2);
    /// `templateExtensions`.
    pub const TEMPLATE_EXTENSIONS: Self = Self(3);
    /// `workspaceFiles`.
    pub const WORKSPACE_FILES: Self = Self(4);

    /// Every list before anything is set.
    pub(super) const AT_FIRST: [&'static [&'static str]; 5] =
        [&[], &["-**/node_modules"], &["ignore"], &[], &[]];

    /// The place of the list among the lists.
    pub(super) fn place(self) -> usize {
        usize::from(self.0)
    }
}

/// A setting that turns things on and off by their names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Switches(u8);

impl Switches {
    /// `analyses`, by the name of an analyzer.
    pub const ANALYSES: Self = Self(0);
    /// `annotations`, by `nil`, `escape`, `inline` and `bounds`.
    pub const ANNOTATIONS: Self = Self(1);
    /// `codelenses`, by the name of a code lens.
    pub const CODELENSES: Self = Self(2);
    /// `hints`, by the name of an inlay hint.
    pub const HINTS: Self = Self(3);
    /// `mcpTools`, by the name of a tool.
    pub const MCP_TOOLS: Self = Self(4);
    /// `semanticTokenModifiers`, by the name of a modifier.
    pub const SEMANTIC_TOKEN_MODIFIERS: Self = Self(5);
    /// `semanticTokenTypes`, by the name of a token type.
    pub const SEMANTIC_TOKEN_TYPES: Self = Self(6);

    /// The names that are on before anything is set, for each. No name
    /// is off then.
    pub(super) const AT_FIRST: [&'static [&'static str]; 7] = [
        &[],
        &["bounds", "escape", "inline", "nil"],
        &[
            "generate",
            "regenerate_cgo",
            "run_govulncheck",
            "tidy",
            "upgrade_dependency",
            "vendor",
        ],
        &[],
        &[],
        &[],
        &[],
    ];

    /// The place of the switches among all of them.
    pub(super) fn place(self) -> usize {
        usize::from(self.0)
    }
}

/// `linksInHover`: what a hover links to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Links {
    /// Nothing: the setting is `false`.
    Off,
    /// The site that `linkTarget` names: the setting is `true`.
    #[default]
    Target,
    /// The documentation gopls serves: the setting is `"gopls"`.
    Gopls,
}
