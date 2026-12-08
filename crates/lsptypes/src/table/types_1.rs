//! Written by `tools/gofixtures` from gopls v0.24.0. Do not edit it:
//! change the tool and run it again, as `crates/lsptypes/CLAUDE.md` says.

use crate::schema::{Shape, Type};

/// Part 1 of the types.
pub const PART: [Type; 128] = [
    Type::slice("[]protocol.TextDocumentIdentifier", 14),
    Type::slice("[]protocol.NotebookDocumentCellContentChanges", 130),
    Type::new(
        "protocol.NotebookDocumentCellContentChanges",
        Shape::Struct(&[94, 32]),
    ),
    Type::new(
        "protocol.VersionedTextDocumentIdentifier",
        Shape::Struct(&[359, 345]),
    ),
    Type::slice("[]protocol.TextDocumentContentChangePartial", 133),
    Type::new(
        "protocol.TextDocumentContentChangePartial",
        Shape::Struct(&[241, 244, 312]),
    ),
    Type::pointer("*protocol.Range", 7),
    Type::pointer("*uint32", 9),
    Type::new(
        "protocol.DidChangeTextDocumentParams",
        Shape::Struct(&[318, 58]),
    ),
    Type::new("protocol.DidChangeWatchedFilesParams", Shape::Struct(&[33])),
    Type::slice("[]protocol.FileEvent", 139),
    Type::new("protocol.FileEvent", Shape::Struct(&[345, 341])),
    Type::new("protocol.FileChangeType", Shape::Uint32),
    Type::new(
        "protocol.DidChangeWorkspaceFoldersParams",
        Shape::Struct(&[111]),
    ),
    Type::new(
        "protocol.WorkspaceFoldersChangeEvent",
        Shape::Struct(&[8, 259]),
    ),
    Type::slice("[]protocol.WorkspaceFolder", 144),
    Type::new("protocol.WorkspaceFolder", Shape::Struct(&[344, 200])),
    Type::new(
        "protocol.DidCloseNotebookDocumentParams",
        Shape::Struct(&[208, 24]),
    ),
    Type::new("protocol.NotebookDocumentIdentifier", Shape::Struct(&[344])),
    Type::new("protocol.DidCloseTextDocumentParams", Shape::Struct(&[315])),
    Type::new(
        "protocol.DidOpenNotebookDocumentParams",
        Shape::Struct(&[209, 23]),
    ),
    Type::new(
        "protocol.NotebookDocument",
        Shape::Struct(&[344, 211, 359, 196, 26]),
    ),
    Type::new("protocol.DidOpenTextDocumentParams", Shape::Struct(&[317])),
    Type::new(
        "protocol.DidSaveNotebookDocumentParams",
        Shape::Struct(&[208]),
    ),
    Type::new(
        "protocol.DidSaveTextDocumentParams",
        Shape::Struct(&[315, 313]),
    ),
    Type::new(
        "protocol.DocumentColorParams",
        Shape::Struct(&[315, 368, 226]),
    ),
    Type::new(
        "protocol.DocumentDiagnosticParams",
        Shape::Struct(&[315, 143, 234, 368, 226]),
    ),
    Type::new(
        "protocol.DocumentFormattingParams",
        Shape::Struct(&[315, 218, 368]),
    ),
    Type::new(
        "protocol.FormattingOptions",
        Shape::Struct(&[302, 157, 339, 155, 338]),
    ),
    Type::new(
        "protocol.DocumentHighlightParams",
        Shape::Struct(&[315, 227, 240, 368, 226]),
    ),
    Type::new("protocol.DocumentLink", Shape::Struct(&[240, 311, 328, 67])),
    Type::new(
        "protocol.DocumentLinkParams",
        Shape::Struct(&[315, 368, 226]),
    ),
    Type::new(
        "protocol.DocumentOnTypeFormattingParams",
        Shape::Struct(&[315, 227, 27, 218]),
    ),
    Type::new(
        "protocol.DocumentRangeFormattingParams",
        Shape::Struct(&[315, 240, 218, 368]),
    ),
    Type::new(
        "protocol.DocumentRangesFormattingParams",
        Shape::Struct(&[315, 246, 218, 368]),
    ),
    Type::slice("[]protocol.Range", 7),
    Type::new(
        "protocol.DocumentSymbolParams",
        Shape::Struct(&[315, 368, 226]),
    ),
    Type::new(
        "protocol.ExecuteCommandParams",
        Shape::Struct(&[47, 16, 129, 128, 368]),
    ),
    Type::slice("[]protocol.FormField", 167),
    Type::new(
        "protocol.FormField",
        Shape::Struct(&[141, 78, 340, 263, 72, 110]),
    ),
    Type::slice("[]protocol.FormAnswer", 169),
    Type::new("protocol.FormAnswer", Shape::Struct(&[141, 347])),
    Type::new(
        "protocol.FoldingRangeParams",
        Shape::Struct(&[315, 368, 226]),
    ),
    Type::new("protocol.HoverParams", Shape::Struct(&[315, 227, 240, 368])),
    Type::new(
        "protocol.ImplementationParams",
        Shape::Struct(&[315, 227, 240, 368, 226]),
    ),
    Type::new("protocol.InitializedParams", Shape::Struct(&[])),
    Type::new(
        "protocol.InlayHint",
        Shape::Struct(&[227, 177, 175, 323, 330, 221, 222, 67]),
    ),
    Type::slice("[]protocol.InlayHintLabelPart", 176),
    Type::new(
        "protocol.InlayHintLabelPart",
        Shape::Struct(&[346, 329, 189, 48]),
    ),
    Type::pointer("*protocol.OrPTooltipPLabel", 178),
    Type::new("protocol.OrPTooltipPLabel", Shape::Union(&[24, 2])),
    Type::pointer("*protocol.Location", 30),
    Type::new("protocol.InlayHintKind", Shape::Uint32),
    Type::pointer("*protocol.OrPTooltip_textDocument_inlayHint", 182),
    Type::new(
        "protocol.OrPTooltip_textDocument_inlayHint",
        Shape::Union(&[24, 2]),
    ),
    Type::new("protocol.InlayHintParams", Shape::Struct(&[315, 240, 368])),
    Type::new(
        "protocol.InlineCompletionParams",
        Shape::Struct(&[62, 315, 227, 240, 368]),
    ),
    Type::new(
        "protocol.InlineCompletionContext",
        Shape::Struct(&[336, 273]),
    ),
    Type::new("protocol.InlineCompletionTriggerKind", Shape::Uint32),
    Type::pointer("*protocol.SelectedCompletionInfo", 188),
    Type::new(
        "protocol.SelectedCompletionInfo",
        Shape::Struct(&[240, 312]),
    ),
    Type::new(
        "protocol.InlineValueParams",
        Shape::Struct(&[315, 240, 63, 368]),
    ),
    Type::new("protocol.InlineValueContext", Shape::Struct(&[132, 294])),
    Type::new(
        "protocol.InteractiveListEnumParams",
        Shape::Struct(&[290, 55, 239]),
    ),
    Type::new(
        "protocol.LinkedEditingRangeParams",
        Shape::Struct(&[315, 227, 240, 368]),
    ),
    Type::new(
        "protocol.MonikerParams",
        Shape::Struct(&[315, 227, 240, 368, 226]),
    ),
    Type::new(
        "protocol.ParamInitialize",
        Shape::Struct(&[236, 35, 187, 271, 272, 22, 148, 332, 368, 372]),
    ),
    Type::pointer("*protocol.ClientInfo", 196),
    Type::new("protocol.ClientInfo", Shape::Struct(&[200, 358])),
    Type::new(
        "protocol.ClientCapabilities",
        Shape::Struct(&[369, 319, 210, 366, 134, 116]),
    ),
    Type::new(
        "protocol.WorkspaceClientCapabilities",
        Shape::Struct(&[
            14, 370, 83, 84, 298, 112, 371, 56, 276, 42, 118, 152, 149, 82, 124, 320,
        ]),
    ),
    Type::pointer("*protocol.WorkspaceEditClientCapabilities", 200),
    Type::new(
        "protocol.WorkspaceEditClientCapabilities",
        Shape::Struct(&[95, 269, 117, 206, 29, 197, 287]),
    ),
    Type::slice("[]protocol.ResourceOperationKind", 202),
    Type::new("protocol.ResourceOperationKind", Shape::Text),
    Type::pointer("*protocol.FailureHandlingKind", 204),
    Type::new("protocol.FailureHandlingKind", Shape::Text),
    Type::pointer("*protocol.ChangeAnnotationsSupportOptions", 206),
    Type::new(
        "protocol.ChangeAnnotationsSupportOptions",
        Shape::Struct(&[136]),
    ),
    Type::new(
        "protocol.DidChangeConfigurationClientCapabilities",
        Shape::Struct(&[105]),
    ),
    Type::new(
        "protocol.DidChangeWatchedFilesClientCapabilities",
        Shape::Struct(&[105, 258]),
    ),
    Type::pointer("*protocol.WorkspaceSymbolClientCapabilities", 210),
    Type::new(
        "protocol.WorkspaceSymbolClientCapabilities",
        Shape::Struct(&[105, 299, 303, 264]),
    ),
    Type::pointer("*protocol.ClientSymbolKindOptions", 212),
    Type::new("protocol.ClientSymbolKindOptions", Shape::Struct(&[354])),
    Type::slice("[]protocol.SymbolKind", 3),
    Type::pointer("*protocol.ClientSymbolTagOptions", 215),
    Type::new("protocol.ClientSymbolTagOptions", Shape::Struct(&[349])),
    Type::pointer("*protocol.ClientSymbolResolveOptions", 217),
    Type::new("protocol.ClientSymbolResolveOptions", Shape::Struct(&[237])),
    Type::pointer("*protocol.ExecuteCommandClientCapabilities", 219),
    Type::new(
        "protocol.ExecuteCommandClientCapabilities",
        Shape::Struct(&[105]),
    ),
    Type::pointer("*protocol.SemanticTokensWorkspaceClientCapabilities", 221),
    Type::new(
        "protocol.SemanticTokensWorkspaceClientCapabilities",
        Shape::Struct(&[253]),
    ),
    Type::pointer("*protocol.CodeLensWorkspaceClientCapabilities", 223),
    Type::new(
        "protocol.CodeLensWorkspaceClientCapabilities",
        Shape::Struct(&[253]),
    ),
    Type::pointer("*protocol.FileOperationClientCapabilities", 225),
    Type::new(
        "protocol.FileOperationClientCapabilities",
        Shape::Struct(&[105, 86, 361, 89, 363, 87, 362]),
    ),
    Type::pointer("*protocol.InlineValueWorkspaceClientCapabilities", 227),
    Type::new(
        "protocol.InlineValueWorkspaceClientCapabilities",
        Shape::Struct(&[253]),
    ),
    Type::pointer("*protocol.InlayHintWorkspaceClientCapabilities", 229),
    Type::new(
        "protocol.InlayHintWorkspaceClientCapabilities",
        Shape::Struct(&[253]),
    ),
    Type::pointer("*protocol.DiagnosticWorkspaceClientCapabilities", 231),
    Type::new(
        "protocol.DiagnosticWorkspaceClientCapabilities",
        Shape::Struct(&[253]),
    ),
    Type::pointer("*protocol.FoldingRangeWorkspaceClientCapabilities", 233),
    Type::new(
        "protocol.FoldingRangeWorkspaceClientCapabilities",
        Shape::Struct(&[253]),
    ),
    Type::pointer("*protocol.TextDocumentContentClientCapabilities", 235),
    Type::new(
        "protocol.TextDocumentContentClientCapabilities",
        Shape::Struct(&[105]),
    ),
    Type::new(
        "protocol.TextDocumentClientCapabilities",
        Shape::Struct(&[
            300, 123, 51, 139, 283, 71, 73, 342, 146, 252, 97, 99, 37, 43, 98, 46, 131, 243, 213,
            260, 125, 275, 238, 20, 277, 186, 198, 343, 153, 150, 80, 151,
        ]),
    ),
    Type::pointer("*protocol.TextDocumentSyncClientCapabilities", 238),
    Type::new(
        "protocol.TextDocumentSyncClientCapabilities",
        Shape::Struct(&[105, 364, 365, 90]),
    ),
    Type::pointer("*protocol.TextDocumentFilterClientCapabilities", 240),
    Type::new(
        "protocol.TextDocumentFilterClientCapabilities",
        Shape::Struct(&[258]),
    ),
    Type::new(
        "protocol.CompletionClientCapabilities",
        Shape::Struct(&[105, 52, 53, 161, 66, 54]),
    ),
    Type::new(
        "protocol.ClientCompletionItemOptions",
        Shape::Struct(&[288, 50, 103, 77, 233, 304, 156, 265, 162, 179]),
    ),
    Type::slice("[]protocol.MarkupKind", 25),
    Type::pointer("*protocol.CompletionItemTagOptions", 245),
    Type::new("protocol.CompletionItemTagOptions", Shape::Struct(&[353])),
    Type::pointer("*protocol.ClientCompletionItemResolveOptions", 247),
    Type::new(
        "protocol.ClientCompletionItemResolveOptions",
        Shape::Struct(&[237]),
    ),
    Type::pointer("*protocol.ClientCompletionItemInsertTextModeOptions", 249),
    Type::new(
        "protocol.ClientCompletionItemInsertTextModeOptions",
        Shape::Struct(&[355]),
    ),
    Type::slice("[]protocol.InsertTextMode", 93),
    Type::pointer("*protocol.ClientCompletionItemOptionsKind", 252),
    Type::new(
        "protocol.ClientCompletionItemOptionsKind",
        Shape::Struct(&[356]),
    ),
    Type::slice("[]protocol.CompletionItemKind", 85),
    Type::pointer("*protocol.CompletionListCapabilities", 255),
    Type::new(
        "protocol.CompletionListCapabilities",
        Shape::Struct(&[168, 15]),
    ),
];
