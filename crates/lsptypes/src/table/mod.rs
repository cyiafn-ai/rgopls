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

/// The types that parameters and answers are decoded into, sorted by
/// the name they are found by, each with its place in [`TYPES`].
pub const ROOTS: [(&str, u16); 75] = [
    ("CallHierarchyIncomingCallsParams", 0),
    ("CallHierarchyOutgoingCallsParams", 12),
    ("CallHierarchyPrepareParams", 13),
    ("CancelParams", 15),
    ("Client.ApplyEdit", 16),
    ("Client.Configuration", 19),
    ("Client.ShowDocument", 20),
    ("Client.ShowMessageRequest", 22),
    ("Client.WorkspaceFolders", 24),
    ("CodeAction", 26),
    ("CodeActionParams", 81),
    ("CodeLens", 86),
    ("CodeLensParams", 87),
    ("ColorPresentationParams", 88),
    ("CompletionItem", 91),
    ("CompletionParams", 107),
    ("CreateFilesParams", 110),
    ("DeclarationParams", 113),
    ("DefinitionParams", 114),
    ("DeleteFilesParams", 115),
    ("DidChangeConfigurationParams", 118),
    ("DidChangeNotebookDocumentParams", 119),
    ("DidChangeTextDocumentParams", 145),
    ("DidChangeWatchedFilesParams", 146),
    ("DidChangeWorkspaceFoldersParams", 150),
    ("DidCloseNotebookDocumentParams", 152),
    ("DidCloseTextDocumentParams", 154),
    ("DidOpenNotebookDocumentParams", 155),
    ("DidOpenTextDocumentParams", 157),
    ("DidSaveNotebookDocumentParams", 158),
    ("DidSaveTextDocumentParams", 159),
    ("DocumentColorParams", 160),
    ("DocumentDiagnosticParams", 161),
    ("DocumentFormattingParams", 162),
    ("DocumentHighlightParams", 164),
    ("DocumentLink", 165),
    ("DocumentLinkParams", 166),
    ("DocumentOnTypeFormattingParams", 167),
    ("DocumentRangeFormattingParams", 168),
    ("DocumentRangesFormattingParams", 169),
    ("DocumentSymbolParams", 171),
    ("ExecuteCommandParams", 172),
    ("FoldingRangeParams", 177),
    ("HoverParams", 178),
    ("ImplementationParams", 179),
    ("InitializedParams", 180),
    ("InlayHint", 181),
    ("InlayHintParams", 190),
    ("InlineCompletionParams", 191),
    ("InlineValueParams", 196),
    ("InteractiveListEnumParams", 198),
    ("LinkedEditingRangeParams", 199),
    ("MonikerParams", 200),
    ("ParamInitialize", 201),
    ("PrepareRenameParams", 372),
    ("ProgressParams", 373),
    ("ReferenceParams", 374),
    ("RenameFilesParams", 376),
    ("RenameParams", 379),
    ("SelectionRangeParams", 380),
    ("SemanticTokensDeltaParams", 382),
    ("SemanticTokensParams", 383),
    ("SemanticTokensRangeParams", 384),
    ("SetTraceParams", 385),
    ("SignatureHelpParams", 386),
    ("TextDocumentContentParams", 398),
    ("TypeDefinitionParams", 399),
    ("TypeHierarchyPrepareParams", 400),
    ("TypeHierarchySubtypesParams", 401),
    ("TypeHierarchySupertypesParams", 403),
    ("WillSaveTextDocumentParams", 404),
    ("WorkDoneProgressCancelParams", 406),
    ("WorkspaceDiagnosticParams", 407),
    ("WorkspaceSymbol", 410),
    ("WorkspaceSymbolParams", 413),
];
