//! Written by `tools/gofixtures` from gopls v0.24.0. Do not edit it:
//! change the tool and run it again, as `crates/lsptypes/CLAUDE.md` says.
//!
//! The types gopls decodes the parameters of requests into, and what
//! they are made of.

mod fields_0;
mod fields_1;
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
pub const FIELDS: [&[Field]; 2] = [&fields_0::PART, &fields_1::PART];

/// The types that parameters and answers are decoded into, sorted by
/// the name they are found by, each with its place in [`TYPES`].
pub const ROOTS: [(&str, u16); 80] = [
    ("Args.ApplyFix", 0),
    ("CallHierarchyIncomingCallsParams", 8),
    ("CallHierarchyOutgoingCallsParams", 15),
    ("CallHierarchyPrepareParams", 16),
    ("CancelParams", 18),
    ("Client.ApplyEdit", 19),
    ("Client.Configuration", 21),
    ("Client.ShowDocument", 22),
    ("Client.ShowMessageRequest", 24),
    ("Client.WorkspaceFolders", 26),
    ("CodeAction", 28),
    ("CodeActionParams", 82),
    ("CodeLens", 87),
    ("CodeLensParams", 88),
    ("ColorPresentationParams", 89),
    ("CompletionItem", 92),
    ("CompletionParams", 108),
    ("CreateFilesParams", 111),
    ("Data.Command", 78),
    ("DeclarationParams", 114),
    ("DefinitionParams", 115),
    ("DeleteFilesParams", 116),
    ("DidChangeConfigurationParams", 119),
    ("DidChangeNotebookDocumentParams", 120),
    ("DidChangeTextDocumentParams", 146),
    ("DidChangeWatchedFilesParams", 147),
    ("DidChangeWorkspaceFoldersParams", 151),
    ("DidCloseNotebookDocumentParams", 153),
    ("DidCloseTextDocumentParams", 155),
    ("DidOpenNotebookDocumentParams", 156),
    ("DidOpenTextDocumentParams", 158),
    ("DidSaveNotebookDocumentParams", 159),
    ("DidSaveTextDocumentParams", 160),
    ("DocumentColorParams", 161),
    ("DocumentDiagnosticParams", 162),
    ("DocumentFormattingParams", 163),
    ("DocumentHighlightParams", 165),
    ("DocumentLink", 166),
    ("DocumentLinkParams", 167),
    ("DocumentOnTypeFormattingParams", 168),
    ("DocumentRangeFormattingParams", 169),
    ("DocumentRangesFormattingParams", 170),
    ("DocumentSymbolParams", 172),
    ("ExecuteCommandParams", 173),
    ("FoldingRangeParams", 178),
    ("Go.Env", 179),
    ("Go.List", 180),
    ("Go.ListM", 190),
    ("HoverParams", 192),
    ("ImplementationParams", 193),
    ("InitializedParams", 194),
    ("InlayHint", 195),
    ("InlayHintParams", 204),
    ("InlineCompletionParams", 205),
    ("InlineValueParams", 210),
    ("InteractiveListEnumParams", 212),
    ("LinkedEditingRangeParams", 213),
    ("MonikerParams", 214),
    ("ParamInitialize", 215),
    ("PrepareRenameParams", 386),
    ("ProgressParams", 387),
    ("ReferenceParams", 388),
    ("RenameFilesParams", 390),
    ("RenameParams", 393),
    ("SelectionRangeParams", 394),
    ("SemanticTokensDeltaParams", 396),
    ("SemanticTokensParams", 397),
    ("SemanticTokensRangeParams", 398),
    ("SetTraceParams", 399),
    ("SignatureHelpParams", 400),
    ("TextDocumentContentParams", 412),
    ("TypeDefinitionParams", 413),
    ("TypeHierarchyPrepareParams", 414),
    ("TypeHierarchySubtypesParams", 415),
    ("TypeHierarchySupertypesParams", 417),
    ("WillSaveTextDocumentParams", 418),
    ("WorkDoneProgressCancelParams", 420),
    ("WorkspaceDiagnosticParams", 421),
    ("WorkspaceSymbol", 424),
    ("WorkspaceSymbolParams", 427),
];
