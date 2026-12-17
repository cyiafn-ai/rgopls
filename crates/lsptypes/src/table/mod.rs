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
pub const ROOTS: [(&str, u16); 82] = [
    ("Args.ApplyFix", 0),
    ("Args.LSP", 8),
    ("Args.Source", 10),
    ("CallHierarchyIncomingCallsParams", 11),
    ("CallHierarchyOutgoingCallsParams", 18),
    ("CallHierarchyPrepareParams", 19),
    ("CancelParams", 21),
    ("Client.ApplyEdit", 22),
    ("Client.Configuration", 24),
    ("Client.ShowDocument", 25),
    ("Client.ShowMessageRequest", 27),
    ("Client.WorkspaceFolders", 29),
    ("CodeAction", 31),
    ("CodeActionParams", 84),
    ("CodeLens", 89),
    ("CodeLensParams", 90),
    ("ColorPresentationParams", 91),
    ("CompletionItem", 94),
    ("CompletionParams", 110),
    ("CreateFilesParams", 113),
    ("Data.Command", 80),
    ("DeclarationParams", 116),
    ("DefinitionParams", 117),
    ("DeleteFilesParams", 118),
    ("DidChangeConfigurationParams", 121),
    ("DidChangeNotebookDocumentParams", 122),
    ("DidChangeTextDocumentParams", 148),
    ("DidChangeWatchedFilesParams", 149),
    ("DidChangeWorkspaceFoldersParams", 153),
    ("DidCloseNotebookDocumentParams", 155),
    ("DidCloseTextDocumentParams", 157),
    ("DidOpenNotebookDocumentParams", 158),
    ("DidOpenTextDocumentParams", 160),
    ("DidSaveNotebookDocumentParams", 161),
    ("DidSaveTextDocumentParams", 162),
    ("DocumentColorParams", 163),
    ("DocumentDiagnosticParams", 164),
    ("DocumentFormattingParams", 165),
    ("DocumentHighlightParams", 167),
    ("DocumentLink", 168),
    ("DocumentLinkParams", 169),
    ("DocumentOnTypeFormattingParams", 170),
    ("DocumentRangeFormattingParams", 171),
    ("DocumentRangesFormattingParams", 172),
    ("DocumentSymbolParams", 174),
    ("ExecuteCommandParams", 175),
    ("FoldingRangeParams", 180),
    ("Go.Env", 181),
    ("Go.List", 182),
    ("Go.ListM", 192),
    ("HoverParams", 194),
    ("ImplementationParams", 195),
    ("InitializedParams", 196),
    ("InlayHint", 197),
    ("InlayHintParams", 206),
    ("InlineCompletionParams", 207),
    ("InlineValueParams", 212),
    ("InteractiveListEnumParams", 214),
    ("LinkedEditingRangeParams", 215),
    ("MonikerParams", 216),
    ("ParamInitialize", 217),
    ("PrepareRenameParams", 388),
    ("ProgressParams", 389),
    ("ReferenceParams", 390),
    ("RenameFilesParams", 392),
    ("RenameParams", 395),
    ("SelectionRangeParams", 396),
    ("SemanticTokensDeltaParams", 398),
    ("SemanticTokensParams", 399),
    ("SemanticTokensRangeParams", 400),
    ("SetTraceParams", 401),
    ("SignatureHelpParams", 402),
    ("TextDocumentContentParams", 414),
    ("TypeDefinitionParams", 415),
    ("TypeHierarchyPrepareParams", 416),
    ("TypeHierarchySubtypesParams", 417),
    ("TypeHierarchySupertypesParams", 419),
    ("WillSaveTextDocumentParams", 420),
    ("WorkDoneProgressCancelParams", 422),
    ("WorkspaceDiagnosticParams", 423),
    ("WorkspaceSymbol", 426),
    ("WorkspaceSymbolParams", 429),
];
