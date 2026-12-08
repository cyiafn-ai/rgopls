//! Written by `tools/gofixtures` from gopls v0.24.0. Do not edit it:
//! change the tool and run it again, as `crates/lsptypes/CLAUDE.md` says.
//!
//! The types gopls decodes the parameters of requests into, and what
//! they are made of.

mod fields_0;
mod types_0;
mod types_1;
mod types_2;
mod types_3;

use crate::schema::{Field, Type};

/// How many types each part of [`TYPES`] but the last holds.
pub const TYPES_PER_PART: usize = 128;
/// How many fields each part of [`FIELDS`] but the last holds.
pub const FIELDS_PER_PART: usize = 400;

/// Every type, in parts. A type is named by its place.
pub const TYPES: [&[Type]; 4] = [
    &types_0::PART,
    &types_1::PART,
    &types_2::PART,
    &types_3::PART,
];

/// Every field, in parts: a name with the type it is read into.
pub const FIELDS: [&[Field]; 1] = [&fields_0::PART];

/// The types that parameters are decoded into, sorted by the name Go
/// gives them, each with its place in [`TYPES`].
pub const ROOTS: [(&str, u16); 70] = [
    ("CallHierarchyIncomingCallsParams", 0),
    ("CallHierarchyOutgoingCallsParams", 12),
    ("CallHierarchyPrepareParams", 13),
    ("CancelParams", 15),
    ("CodeAction", 16),
    ("CodeActionParams", 72),
    ("CodeLens", 77),
    ("CodeLensParams", 78),
    ("ColorPresentationParams", 79),
    ("CompletionItem", 82),
    ("CompletionParams", 98),
    ("CreateFilesParams", 101),
    ("DeclarationParams", 104),
    ("DefinitionParams", 105),
    ("DeleteFilesParams", 106),
    ("DidChangeConfigurationParams", 109),
    ("DidChangeNotebookDocumentParams", 110),
    ("DidChangeTextDocumentParams", 136),
    ("DidChangeWatchedFilesParams", 137),
    ("DidChangeWorkspaceFoldersParams", 141),
    ("DidCloseNotebookDocumentParams", 145),
    ("DidCloseTextDocumentParams", 147),
    ("DidOpenNotebookDocumentParams", 148),
    ("DidOpenTextDocumentParams", 150),
    ("DidSaveNotebookDocumentParams", 151),
    ("DidSaveTextDocumentParams", 152),
    ("DocumentColorParams", 153),
    ("DocumentDiagnosticParams", 154),
    ("DocumentFormattingParams", 155),
    ("DocumentHighlightParams", 157),
    ("DocumentLink", 158),
    ("DocumentLinkParams", 159),
    ("DocumentOnTypeFormattingParams", 160),
    ("DocumentRangeFormattingParams", 161),
    ("DocumentRangesFormattingParams", 162),
    ("DocumentSymbolParams", 164),
    ("ExecuteCommandParams", 165),
    ("FoldingRangeParams", 170),
    ("HoverParams", 171),
    ("ImplementationParams", 172),
    ("InitializedParams", 173),
    ("InlayHint", 174),
    ("InlayHintParams", 183),
    ("InlineCompletionParams", 184),
    ("InlineValueParams", 189),
    ("InteractiveListEnumParams", 191),
    ("LinkedEditingRangeParams", 192),
    ("MonikerParams", 193),
    ("ParamInitialize", 194),
    ("PrepareRenameParams", 365),
    ("ProgressParams", 366),
    ("ReferenceParams", 367),
    ("RenameFilesParams", 369),
    ("RenameParams", 372),
    ("SelectionRangeParams", 373),
    ("SemanticTokensDeltaParams", 375),
    ("SemanticTokensParams", 376),
    ("SemanticTokensRangeParams", 377),
    ("SetTraceParams", 378),
    ("SignatureHelpParams", 379),
    ("TextDocumentContentParams", 391),
    ("TypeDefinitionParams", 392),
    ("TypeHierarchyPrepareParams", 393),
    ("TypeHierarchySubtypesParams", 394),
    ("TypeHierarchySupertypesParams", 396),
    ("WillSaveTextDocumentParams", 397),
    ("WorkDoneProgressCancelParams", 399),
    ("WorkspaceDiagnosticParams", 400),
    ("WorkspaceSymbol", 403),
    ("WorkspaceSymbolParams", 406),
];
