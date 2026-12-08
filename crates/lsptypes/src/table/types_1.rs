//! Written by `tools/gofixtures` from gopls v0.24.0. Do not edit it:
//! change the tool and run it again, as `crates/lsptypes/CLAUDE.md` says.

use crate::schema::{Shape, Type};

/// Part 1 of the types.
pub const PART: [Type; 128] = [
    Type::new(
        "protocol.NotebookCellArrayChange",
        Shape::Struct(&[296, 75, 27]),
    ),
    Type::slice("[]protocol.NotebookCell", 130),
    Type::new("protocol.NotebookCell", Shape::Struct(&[177, 94, 199, 115])),
    Type::new("protocol.NotebookCellKind", Shape::Uint32),
    Type::pointer("*protocol.ExecutionSummary", 133),
    Type::new("protocol.ExecutionSummary", Shape::Struct(&[114, 299])),
    Type::slice("[]protocol.TextDocumentItem", 135),
    Type::new(
        "protocol.TextDocumentItem",
        Shape::Struct(&[348, 185, 362, 315]),
    ),
    Type::new("protocol.LanguageKind", Shape::Text),
    Type::slice("[]protocol.TextDocumentIdentifier", 14),
    Type::slice("[]protocol.NotebookDocumentCellContentChanges", 139),
    Type::new(
        "protocol.NotebookDocumentCellContentChanges",
        Shape::Struct(&[95, 33]),
    ),
    Type::new(
        "protocol.VersionedTextDocumentIdentifier",
        Shape::Struct(&[362, 348]),
    ),
    Type::slice("[]protocol.TextDocumentContentChangePartial", 142),
    Type::new(
        "protocol.TextDocumentContentChangePartial",
        Shape::Struct(&[244, 247, 315]),
    ),
    Type::pointer("*protocol.Range", 7),
    Type::pointer("*uint32", 9),
    Type::new(
        "protocol.DidChangeTextDocumentParams",
        Shape::Struct(&[321, 59]),
    ),
    Type::new("protocol.DidChangeWatchedFilesParams", Shape::Struct(&[34])),
    Type::slice("[]protocol.FileEvent", 148),
    Type::new("protocol.FileEvent", Shape::Struct(&[348, 344])),
    Type::new("protocol.FileChangeType", Shape::Uint32),
    Type::new(
        "protocol.DidChangeWorkspaceFoldersParams",
        Shape::Struct(&[112]),
    ),
    Type::new(
        "protocol.WorkspaceFoldersChangeEvent",
        Shape::Struct(&[8, 262]),
    ),
    Type::new(
        "protocol.DidCloseNotebookDocumentParams",
        Shape::Struct(&[211, 25]),
    ),
    Type::new("protocol.NotebookDocumentIdentifier", Shape::Struct(&[347])),
    Type::new("protocol.DidCloseTextDocumentParams", Shape::Struct(&[318])),
    Type::new(
        "protocol.DidOpenNotebookDocumentParams",
        Shape::Struct(&[212, 24]),
    ),
    Type::new(
        "protocol.NotebookDocument",
        Shape::Struct(&[347, 214, 362, 199, 27]),
    ),
    Type::new("protocol.DidOpenTextDocumentParams", Shape::Struct(&[320])),
    Type::new(
        "protocol.DidSaveNotebookDocumentParams",
        Shape::Struct(&[211]),
    ),
    Type::new(
        "protocol.DidSaveTextDocumentParams",
        Shape::Struct(&[318, 316]),
    ),
    Type::new(
        "protocol.DocumentColorParams",
        Shape::Struct(&[318, 371, 229]),
    ),
    Type::new(
        "protocol.DocumentDiagnosticParams",
        Shape::Struct(&[318, 146, 237, 371, 229]),
    ),
    Type::new(
        "protocol.DocumentFormattingParams",
        Shape::Struct(&[318, 221, 371]),
    ),
    Type::new(
        "protocol.FormattingOptions",
        Shape::Struct(&[305, 160, 342, 158, 341]),
    ),
    Type::new(
        "protocol.DocumentHighlightParams",
        Shape::Struct(&[318, 230, 243, 371, 229]),
    ),
    Type::new("protocol.DocumentLink", Shape::Struct(&[243, 314, 331, 68])),
    Type::new(
        "protocol.DocumentLinkParams",
        Shape::Struct(&[318, 371, 229]),
    ),
    Type::new(
        "protocol.DocumentOnTypeFormattingParams",
        Shape::Struct(&[318, 230, 28, 221]),
    ),
    Type::new(
        "protocol.DocumentRangeFormattingParams",
        Shape::Struct(&[318, 243, 221, 371]),
    ),
    Type::new(
        "protocol.DocumentRangesFormattingParams",
        Shape::Struct(&[318, 249, 221, 371]),
    ),
    Type::slice("[]protocol.Range", 7),
    Type::new(
        "protocol.DocumentSymbolParams",
        Shape::Struct(&[318, 371, 229]),
    ),
    Type::new(
        "protocol.ExecuteCommandParams",
        Shape::Struct(&[48, 17, 132, 131, 371]),
    ),
    Type::slice("[]protocol.FormField", 174),
    Type::new(
        "protocol.FormField",
        Shape::Struct(&[144, 79, 343, 266, 73, 111]),
    ),
    Type::slice("[]protocol.FormAnswer", 176),
    Type::new("protocol.FormAnswer", Shape::Struct(&[144, 350])),
    Type::new(
        "protocol.FoldingRangeParams",
        Shape::Struct(&[318, 371, 229]),
    ),
    Type::new("protocol.HoverParams", Shape::Struct(&[318, 230, 243, 371])),
    Type::new(
        "protocol.ImplementationParams",
        Shape::Struct(&[318, 230, 243, 371, 229]),
    ),
    Type::new("protocol.InitializedParams", Shape::Struct(&[])),
    Type::new(
        "protocol.InlayHint",
        Shape::Struct(&[230, 180, 178, 326, 333, 224, 225, 68]),
    ),
    Type::slice("[]protocol.InlayHintLabelPart", 183),
    Type::new(
        "protocol.InlayHintLabelPart",
        Shape::Struct(&[349, 332, 192, 49]),
    ),
    Type::pointer("*protocol.OrPTooltipPLabel", 185),
    Type::new("protocol.OrPTooltipPLabel", Shape::Union(&[34, 2])),
    Type::pointer("*protocol.Location", 40),
    Type::new("protocol.InlayHintKind", Shape::Uint32),
    Type::pointer("*protocol.OrPTooltip_textDocument_inlayHint", 189),
    Type::new(
        "protocol.OrPTooltip_textDocument_inlayHint",
        Shape::Union(&[34, 2]),
    ),
    Type::new("protocol.InlayHintParams", Shape::Struct(&[318, 243, 371])),
    Type::new(
        "protocol.InlineCompletionParams",
        Shape::Struct(&[63, 318, 230, 243, 371]),
    ),
    Type::new(
        "protocol.InlineCompletionContext",
        Shape::Struct(&[339, 276]),
    ),
    Type::new("protocol.InlineCompletionTriggerKind", Shape::Uint32),
    Type::pointer("*protocol.SelectedCompletionInfo", 195),
    Type::new(
        "protocol.SelectedCompletionInfo",
        Shape::Struct(&[243, 315]),
    ),
    Type::new(
        "protocol.InlineValueParams",
        Shape::Struct(&[318, 243, 64, 371]),
    ),
    Type::new("protocol.InlineValueContext", Shape::Struct(&[135, 297])),
    Type::new(
        "protocol.InteractiveListEnumParams",
        Shape::Struct(&[293, 56, 242]),
    ),
    Type::new(
        "protocol.LinkedEditingRangeParams",
        Shape::Struct(&[318, 230, 243, 371]),
    ),
    Type::new(
        "protocol.MonikerParams",
        Shape::Struct(&[318, 230, 243, 371, 229]),
    ),
    Type::new(
        "protocol.ParamInitialize",
        Shape::Struct(&[239, 36, 190, 274, 275, 23, 151, 335, 371, 375]),
    ),
    Type::pointer("*protocol.ClientInfo", 203),
    Type::new("protocol.ClientInfo", Shape::Struct(&[203, 361])),
    Type::new(
        "protocol.ClientCapabilities",
        Shape::Struct(&[372, 322, 213, 369, 137, 117]),
    ),
    Type::new(
        "protocol.WorkspaceClientCapabilities",
        Shape::Struct(&[
            15, 373, 84, 85, 301, 113, 374, 57, 279, 43, 121, 155, 152, 83, 127, 323,
        ]),
    ),
    Type::pointer("*protocol.WorkspaceEditClientCapabilities", 207),
    Type::new(
        "protocol.WorkspaceEditClientCapabilities",
        Shape::Struct(&[96, 272, 119, 209, 30, 200, 290]),
    ),
    Type::slice("[]protocol.ResourceOperationKind", 209),
    Type::new("protocol.ResourceOperationKind", Shape::Text),
    Type::pointer("*protocol.FailureHandlingKind", 211),
    Type::new("protocol.FailureHandlingKind", Shape::Text),
    Type::pointer("*protocol.ChangeAnnotationsSupportOptions", 213),
    Type::new(
        "protocol.ChangeAnnotationsSupportOptions",
        Shape::Struct(&[139]),
    ),
    Type::new(
        "protocol.DidChangeConfigurationClientCapabilities",
        Shape::Struct(&[106]),
    ),
    Type::new(
        "protocol.DidChangeWatchedFilesClientCapabilities",
        Shape::Struct(&[106, 261]),
    ),
    Type::pointer("*protocol.WorkspaceSymbolClientCapabilities", 217),
    Type::new(
        "protocol.WorkspaceSymbolClientCapabilities",
        Shape::Struct(&[106, 302, 306, 267]),
    ),
    Type::pointer("*protocol.ClientSymbolKindOptions", 219),
    Type::new("protocol.ClientSymbolKindOptions", Shape::Struct(&[357])),
    Type::slice("[]protocol.SymbolKind", 3),
    Type::pointer("*protocol.ClientSymbolTagOptions", 222),
    Type::new("protocol.ClientSymbolTagOptions", Shape::Struct(&[352])),
    Type::pointer("*protocol.ClientSymbolResolveOptions", 224),
    Type::new("protocol.ClientSymbolResolveOptions", Shape::Struct(&[240])),
    Type::pointer("*protocol.ExecuteCommandClientCapabilities", 226),
    Type::new(
        "protocol.ExecuteCommandClientCapabilities",
        Shape::Struct(&[106]),
    ),
    Type::pointer("*protocol.SemanticTokensWorkspaceClientCapabilities", 228),
    Type::new(
        "protocol.SemanticTokensWorkspaceClientCapabilities",
        Shape::Struct(&[256]),
    ),
    Type::pointer("*protocol.CodeLensWorkspaceClientCapabilities", 230),
    Type::new(
        "protocol.CodeLensWorkspaceClientCapabilities",
        Shape::Struct(&[256]),
    ),
    Type::pointer("*protocol.FileOperationClientCapabilities", 232),
    Type::new(
        "protocol.FileOperationClientCapabilities",
        Shape::Struct(&[106, 87, 364, 90, 366, 88, 365]),
    ),
    Type::pointer("*protocol.InlineValueWorkspaceClientCapabilities", 234),
    Type::new(
        "protocol.InlineValueWorkspaceClientCapabilities",
        Shape::Struct(&[256]),
    ),
    Type::pointer("*protocol.InlayHintWorkspaceClientCapabilities", 236),
    Type::new(
        "protocol.InlayHintWorkspaceClientCapabilities",
        Shape::Struct(&[256]),
    ),
    Type::pointer("*protocol.DiagnosticWorkspaceClientCapabilities", 238),
    Type::new(
        "protocol.DiagnosticWorkspaceClientCapabilities",
        Shape::Struct(&[256]),
    ),
    Type::pointer("*protocol.FoldingRangeWorkspaceClientCapabilities", 240),
    Type::new(
        "protocol.FoldingRangeWorkspaceClientCapabilities",
        Shape::Struct(&[256]),
    ),
    Type::pointer("*protocol.TextDocumentContentClientCapabilities", 242),
    Type::new(
        "protocol.TextDocumentContentClientCapabilities",
        Shape::Struct(&[106]),
    ),
    Type::new(
        "protocol.TextDocumentClientCapabilities",
        Shape::Struct(&[
            303, 126, 52, 142, 286, 72, 74, 345, 149, 255, 98, 100, 38, 44, 99, 47, 134, 246, 216,
            263, 128, 278, 241, 21, 280, 189, 201, 346, 156, 153, 81, 154,
        ]),
    ),
    Type::pointer("*protocol.TextDocumentSyncClientCapabilities", 245),
    Type::new(
        "protocol.TextDocumentSyncClientCapabilities",
        Shape::Struct(&[106, 367, 368, 91]),
    ),
    Type::pointer("*protocol.TextDocumentFilterClientCapabilities", 247),
    Type::new(
        "protocol.TextDocumentFilterClientCapabilities",
        Shape::Struct(&[261]),
    ),
    Type::new(
        "protocol.CompletionClientCapabilities",
        Shape::Struct(&[106, 53, 54, 164, 67, 55]),
    ),
    Type::new(
        "protocol.ClientCompletionItemOptions",
        Shape::Struct(&[291, 51, 104, 78, 236, 307, 159, 268, 165, 182]),
    ),
    Type::slice("[]protocol.MarkupKind", 35),
    Type::pointer("*protocol.CompletionItemTagOptions", 252),
    Type::new("protocol.CompletionItemTagOptions", Shape::Struct(&[356])),
    Type::pointer("*protocol.ClientCompletionItemResolveOptions", 254),
    Type::new(
        "protocol.ClientCompletionItemResolveOptions",
        Shape::Struct(&[240]),
    ),
    Type::pointer("*protocol.ClientCompletionItemInsertTextModeOptions", 256),
];
