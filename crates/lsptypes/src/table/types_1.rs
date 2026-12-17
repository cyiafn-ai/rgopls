//! Written by `tools/gofixtures` from gopls v0.24.0. Do not edit it:
//! change the tool and run it again, as `crates/lsptypes/CLAUDE.md` says.

use crate::schema::{Shape, Type};

/// Part 1 of the types.
pub const PART: [Type; 128] = [
    Type::new(
        "protocol.NotebookDocumentCellChanges",
        Shape::Struct(&[351, 121, 370]),
    ),
    Type::pointer("*protocol.NotebookDocumentCellChangeStructure", 130),
    Type::new(
        "protocol.NotebookDocumentCellChangeStructure",
        Shape::Struct(&[69, 140, 137]),
    ),
    Type::new(
        "protocol.NotebookCellArrayChange",
        Shape::Struct(&[349, 126, 78]),
    ),
    Type::slice("[]protocol.NotebookCell", 133),
    Type::new(
        "protocol.NotebookCell",
        Shape::Struct(&[228, 145, 250, 166]),
    ),
    Type::new("protocol.NotebookCellKind", Shape::Uint32),
    Type::pointer("*protocol.ExecutionSummary", 136),
    Type::new("protocol.ExecutionSummary", Shape::Struct(&[165, 352])),
    Type::slice("[]protocol.TextDocumentItem", 138),
    Type::new(
        "protocol.TextDocumentItem",
        Shape::Struct(&[401, 236, 415, 368]),
    ),
    Type::new("protocol.LanguageKind", Shape::Text),
    Type::slice("[]protocol.TextDocumentIdentifier", 20),
    Type::slice("[]protocol.NotebookDocumentCellContentChanges", 142),
    Type::new(
        "protocol.NotebookDocumentCellContentChanges",
        Shape::Struct(&[146, 84]),
    ),
    Type::new(
        "protocol.VersionedTextDocumentIdentifier",
        Shape::Struct(&[415, 401]),
    ),
    Type::slice("[]protocol.TextDocumentContentChangePartial", 145),
    Type::new(
        "protocol.TextDocumentContentChangePartial",
        Shape::Struct(&[297, 300, 368]),
    ),
    Type::pointer("*protocol.Range", 4),
    Type::pointer("*uint32", 6),
    Type::new(
        "protocol.DidChangeTextDocumentParams",
        Shape::Struct(&[374, 110]),
    ),
    Type::new("protocol.DidChangeWatchedFilesParams", Shape::Struct(&[85])),
    Type::slice("[]protocol.FileEvent", 151),
    Type::new("protocol.FileEvent", Shape::Struct(&[401, 397])),
    Type::new("protocol.FileChangeType", Shape::Uint32),
    Type::new(
        "protocol.DidChangeWorkspaceFoldersParams",
        Shape::Struct(&[163]),
    ),
    Type::new(
        "protocol.WorkspaceFoldersChangeEvent",
        Shape::Struct(&[59, 315]),
    ),
    Type::new(
        "protocol.DidCloseNotebookDocumentParams",
        Shape::Struct(&[263, 76]),
    ),
    Type::new("protocol.NotebookDocumentIdentifier", Shape::Struct(&[400])),
    Type::new("protocol.DidCloseTextDocumentParams", Shape::Struct(&[371])),
    Type::new(
        "protocol.DidOpenNotebookDocumentParams",
        Shape::Struct(&[264, 75]),
    ),
    Type::new(
        "protocol.NotebookDocument",
        Shape::Struct(&[400, 266, 415, 250, 78]),
    ),
    Type::new("protocol.DidOpenTextDocumentParams", Shape::Struct(&[373])),
    Type::new(
        "protocol.DidSaveNotebookDocumentParams",
        Shape::Struct(&[263]),
    ),
    Type::new(
        "protocol.DidSaveTextDocumentParams",
        Shape::Struct(&[371, 369]),
    ),
    Type::new(
        "protocol.DocumentColorParams",
        Shape::Struct(&[371, 424, 282]),
    ),
    Type::new(
        "protocol.DocumentDiagnosticParams",
        Shape::Struct(&[371, 197, 290, 424, 282]),
    ),
    Type::new(
        "protocol.DocumentFormattingParams",
        Shape::Struct(&[371, 273, 424]),
    ),
    Type::new(
        "protocol.FormattingOptions",
        Shape::Struct(&[358, 211, 395, 209, 394]),
    ),
    Type::new(
        "protocol.DocumentHighlightParams",
        Shape::Struct(&[371, 283, 296, 424, 282]),
    ),
    Type::new(
        "protocol.DocumentLink",
        Shape::Struct(&[296, 367, 384, 119]),
    ),
    Type::new(
        "protocol.DocumentLinkParams",
        Shape::Struct(&[371, 424, 282]),
    ),
    Type::new(
        "protocol.DocumentOnTypeFormattingParams",
        Shape::Struct(&[371, 283, 79, 273]),
    ),
    Type::new(
        "protocol.DocumentRangeFormattingParams",
        Shape::Struct(&[371, 296, 273, 424]),
    ),
    Type::new(
        "protocol.DocumentRangesFormattingParams",
        Shape::Struct(&[371, 302, 273, 424]),
    ),
    Type::slice("[]protocol.Range", 4),
    Type::new(
        "protocol.DocumentSymbolParams",
        Shape::Struct(&[371, 424, 282]),
    ),
    Type::new(
        "protocol.ExecuteCommandParams",
        Shape::Struct(&[99, 68, 183, 182, 424]),
    ),
    Type::slice("[]protocol.FormField", 177),
    Type::new(
        "protocol.FormField",
        Shape::Struct(&[195, 130, 396, 319, 124, 162]),
    ),
    Type::slice("[]protocol.FormAnswer", 179),
    Type::new("protocol.FormAnswer", Shape::Struct(&[195, 403])),
    Type::new(
        "protocol.FoldingRangeParams",
        Shape::Struct(&[371, 424, 282]),
    ),
    Type::map("map[string]string", 1, 1),
    Type::new(
        "packages.jsonPackage",
        Shape::Struct(&[
            26, 9, 34, 45, 15, 19, 3, 23, 24, 11, 10, 0, 2, 1, 31, 22, 16, 41, 43, 42, 44, 28, 25,
            7, 33, 46, 47, 53, 54, 18, 6, 14, 8,
        ]),
    ),
    Type::pointer("*packages.Module", 184),
    Type::new(
        "packages.Module",
        Shape::Struct(&[35, 51, 38, 49, 32, 29, 9, 20, 21, 13]),
    ),
    Type::pointer("*time.Time", 186),
    Type::new("time.Time", Shape::Time),
    Type::pointer("*packages.ModuleError", 188),
    Type::new("packages.ModuleError", Shape::Struct(&[12])),
    Type::pointer("*packagesinternal.PackageError", 190),
    Type::new(
        "packagesinternal.PackageError",
        Shape::Struct(&[27, 36, 12]),
    ),
    Type::slice("[]*packagesinternal.PackageError", 189),
    Type::new(
        "gocommand.ModuleJSON",
        Shape::Struct(&[35, 51, 52, 39, 49, 50, 32, 29, 9, 20, 21]),
    ),
    Type::pointer("*gocommand.ModuleJSON", 192),
    Type::new("protocol.HoverParams", Shape::Struct(&[371, 283, 296, 424])),
    Type::new(
        "protocol.ImplementationParams",
        Shape::Struct(&[371, 283, 296, 424, 282]),
    ),
    Type::new("protocol.InitializedParams", Shape::Struct(&[])),
    Type::new(
        "protocol.InlayHint",
        Shape::Struct(&[283, 231, 229, 379, 386, 276, 277, 119]),
    ),
    Type::slice("[]protocol.InlayHintLabelPart", 199),
    Type::new(
        "protocol.InlayHintLabelPart",
        Shape::Struct(&[402, 385, 243, 100]),
    ),
    Type::pointer("*protocol.OrPTooltipPLabel", 201),
    Type::new("protocol.OrPTooltipPLabel", Shape::Union(&[39, 1])),
    Type::pointer("*protocol.Location", 2),
    Type::new("protocol.InlayHintKind", Shape::Uint32),
    Type::pointer("*protocol.OrPTooltip_textDocument_inlayHint", 205),
    Type::new(
        "protocol.OrPTooltip_textDocument_inlayHint",
        Shape::Union(&[39, 1]),
    ),
    Type::new("protocol.InlayHintParams", Shape::Struct(&[371, 296, 424])),
    Type::new(
        "protocol.InlineCompletionParams",
        Shape::Struct(&[114, 371, 283, 296, 424]),
    ),
    Type::new(
        "protocol.InlineCompletionContext",
        Shape::Struct(&[392, 329]),
    ),
    Type::new("protocol.InlineCompletionTriggerKind", Shape::Uint32),
    Type::pointer("*protocol.SelectedCompletionInfo", 211),
    Type::new(
        "protocol.SelectedCompletionInfo",
        Shape::Struct(&[296, 368]),
    ),
    Type::new(
        "protocol.InlineValueParams",
        Shape::Struct(&[371, 296, 115, 424]),
    ),
    Type::new("protocol.InlineValueContext", Shape::Struct(&[186, 350])),
    Type::new(
        "protocol.InteractiveListEnumParams",
        Shape::Struct(&[346, 107, 295]),
    ),
    Type::new(
        "protocol.LinkedEditingRangeParams",
        Shape::Struct(&[371, 283, 296, 424]),
    ),
    Type::new(
        "protocol.MonikerParams",
        Shape::Struct(&[371, 283, 296, 424, 282]),
    ),
    Type::new(
        "protocol.ParamInitialize",
        Shape::Struct(&[292, 87, 241, 327, 328, 74, 202, 388, 424, 428]),
    ),
    Type::pointer("*protocol.ClientInfo", 219),
    Type::new("protocol.ClientInfo", Shape::Struct(&[255, 414])),
    Type::new(
        "protocol.ClientCapabilities",
        Shape::Struct(&[425, 375, 265, 422, 188, 168]),
    ),
    Type::new(
        "protocol.WorkspaceClientCapabilities",
        Shape::Struct(&[
            66, 426, 135, 136, 354, 164, 427, 108, 332, 94, 172, 206, 203, 134, 178, 376,
        ]),
    ),
    Type::pointer("*protocol.WorkspaceEditClientCapabilities", 223),
    Type::new(
        "protocol.WorkspaceEditClientCapabilities",
        Shape::Struct(&[147, 325, 170, 261, 81, 251, 343]),
    ),
    Type::slice("[]protocol.ResourceOperationKind", 225),
    Type::new("protocol.ResourceOperationKind", Shape::Text),
    Type::pointer("*protocol.FailureHandlingKind", 227),
    Type::new("protocol.FailureHandlingKind", Shape::Text),
    Type::pointer("*protocol.ChangeAnnotationsSupportOptions", 229),
    Type::new(
        "protocol.ChangeAnnotationsSupportOptions",
        Shape::Struct(&[190]),
    ),
    Type::new(
        "protocol.DidChangeConfigurationClientCapabilities",
        Shape::Struct(&[157]),
    ),
    Type::new(
        "protocol.DidChangeWatchedFilesClientCapabilities",
        Shape::Struct(&[157, 314]),
    ),
    Type::pointer("*protocol.WorkspaceSymbolClientCapabilities", 233),
    Type::new(
        "protocol.WorkspaceSymbolClientCapabilities",
        Shape::Struct(&[157, 355, 359, 320]),
    ),
    Type::pointer("*protocol.ClientSymbolKindOptions", 235),
    Type::new("protocol.ClientSymbolKindOptions", Shape::Struct(&[410])),
    Type::slice("[]protocol.SymbolKind", 13),
    Type::pointer("*protocol.ClientSymbolTagOptions", 238),
    Type::new("protocol.ClientSymbolTagOptions", Shape::Struct(&[405])),
    Type::pointer("*protocol.ClientSymbolResolveOptions", 240),
    Type::new("protocol.ClientSymbolResolveOptions", Shape::Struct(&[293])),
    Type::pointer("*protocol.ExecuteCommandClientCapabilities", 242),
    Type::new(
        "protocol.ExecuteCommandClientCapabilities",
        Shape::Struct(&[157]),
    ),
    Type::pointer("*protocol.SemanticTokensWorkspaceClientCapabilities", 244),
    Type::new(
        "protocol.SemanticTokensWorkspaceClientCapabilities",
        Shape::Struct(&[309]),
    ),
    Type::pointer("*protocol.CodeLensWorkspaceClientCapabilities", 246),
    Type::new(
        "protocol.CodeLensWorkspaceClientCapabilities",
        Shape::Struct(&[309]),
    ),
    Type::pointer("*protocol.FileOperationClientCapabilities", 248),
    Type::new(
        "protocol.FileOperationClientCapabilities",
        Shape::Struct(&[157, 138, 417, 141, 419, 139, 418]),
    ),
    Type::pointer("*protocol.InlineValueWorkspaceClientCapabilities", 250),
    Type::new(
        "protocol.InlineValueWorkspaceClientCapabilities",
        Shape::Struct(&[309]),
    ),
    Type::pointer("*protocol.InlayHintWorkspaceClientCapabilities", 252),
    Type::new(
        "protocol.InlayHintWorkspaceClientCapabilities",
        Shape::Struct(&[309]),
    ),
    Type::pointer("*protocol.DiagnosticWorkspaceClientCapabilities", 254),
    Type::new(
        "protocol.DiagnosticWorkspaceClientCapabilities",
        Shape::Struct(&[309]),
    ),
    Type::pointer("*protocol.FoldingRangeWorkspaceClientCapabilities", 256),
];
