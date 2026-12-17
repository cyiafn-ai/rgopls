//! Written by `tools/gofixtures` from gopls v0.24.0. Do not edit it:
//! change the tool and run it again, as `crates/lsptypes/CLAUDE.md` says.

use crate::schema::{Shape, Type};

/// Part 1 of the types.
pub const PART: [Type; 128] = [
    Type::new(
        "protocol.NotebookDocumentCellChangeStructure",
        Shape::Struct(&[69, 140, 137]),
    ),
    Type::new(
        "protocol.NotebookCellArrayChange",
        Shape::Struct(&[347, 126, 78]),
    ),
    Type::slice("[]protocol.NotebookCell", 131),
    Type::new(
        "protocol.NotebookCell",
        Shape::Struct(&[228, 145, 250, 166]),
    ),
    Type::new("protocol.NotebookCellKind", Shape::Uint32),
    Type::pointer("*protocol.ExecutionSummary", 134),
    Type::new("protocol.ExecutionSummary", Shape::Struct(&[165, 350])),
    Type::slice("[]protocol.TextDocumentItem", 136),
    Type::new(
        "protocol.TextDocumentItem",
        Shape::Struct(&[399, 236, 413, 366]),
    ),
    Type::new("protocol.LanguageKind", Shape::Text),
    Type::slice("[]protocol.TextDocumentIdentifier", 17),
    Type::slice("[]protocol.NotebookDocumentCellContentChanges", 140),
    Type::new(
        "protocol.NotebookDocumentCellContentChanges",
        Shape::Struct(&[146, 84]),
    ),
    Type::new(
        "protocol.VersionedTextDocumentIdentifier",
        Shape::Struct(&[413, 399]),
    ),
    Type::slice("[]protocol.TextDocumentContentChangePartial", 143),
    Type::new(
        "protocol.TextDocumentContentChangePartial",
        Shape::Struct(&[295, 298, 366]),
    ),
    Type::pointer("*protocol.Range", 4),
    Type::pointer("*uint32", 6),
    Type::new(
        "protocol.DidChangeTextDocumentParams",
        Shape::Struct(&[372, 110]),
    ),
    Type::new("protocol.DidChangeWatchedFilesParams", Shape::Struct(&[85])),
    Type::slice("[]protocol.FileEvent", 149),
    Type::new("protocol.FileEvent", Shape::Struct(&[399, 395])),
    Type::new("protocol.FileChangeType", Shape::Uint32),
    Type::new(
        "protocol.DidChangeWorkspaceFoldersParams",
        Shape::Struct(&[163]),
    ),
    Type::new(
        "protocol.WorkspaceFoldersChangeEvent",
        Shape::Struct(&[59, 313]),
    ),
    Type::new(
        "protocol.DidCloseNotebookDocumentParams",
        Shape::Struct(&[262, 76]),
    ),
    Type::new("protocol.NotebookDocumentIdentifier", Shape::Struct(&[398])),
    Type::new("protocol.DidCloseTextDocumentParams", Shape::Struct(&[369])),
    Type::new(
        "protocol.DidOpenNotebookDocumentParams",
        Shape::Struct(&[263, 75]),
    ),
    Type::new(
        "protocol.NotebookDocument",
        Shape::Struct(&[398, 265, 413, 250, 78]),
    ),
    Type::new("protocol.DidOpenTextDocumentParams", Shape::Struct(&[371])),
    Type::new(
        "protocol.DidSaveNotebookDocumentParams",
        Shape::Struct(&[262]),
    ),
    Type::new(
        "protocol.DidSaveTextDocumentParams",
        Shape::Struct(&[369, 367]),
    ),
    Type::new(
        "protocol.DocumentColorParams",
        Shape::Struct(&[369, 422, 280]),
    ),
    Type::new(
        "protocol.DocumentDiagnosticParams",
        Shape::Struct(&[369, 197, 288, 422, 280]),
    ),
    Type::new(
        "protocol.DocumentFormattingParams",
        Shape::Struct(&[369, 272, 422]),
    ),
    Type::new(
        "protocol.FormattingOptions",
        Shape::Struct(&[356, 211, 393, 209, 392]),
    ),
    Type::new(
        "protocol.DocumentHighlightParams",
        Shape::Struct(&[369, 281, 294, 422, 280]),
    ),
    Type::new(
        "protocol.DocumentLink",
        Shape::Struct(&[294, 365, 382, 119]),
    ),
    Type::new(
        "protocol.DocumentLinkParams",
        Shape::Struct(&[369, 422, 280]),
    ),
    Type::new(
        "protocol.DocumentOnTypeFormattingParams",
        Shape::Struct(&[369, 281, 79, 272]),
    ),
    Type::new(
        "protocol.DocumentRangeFormattingParams",
        Shape::Struct(&[369, 294, 272, 422]),
    ),
    Type::new(
        "protocol.DocumentRangesFormattingParams",
        Shape::Struct(&[369, 300, 272, 422]),
    ),
    Type::slice("[]protocol.Range", 4),
    Type::new(
        "protocol.DocumentSymbolParams",
        Shape::Struct(&[369, 422, 280]),
    ),
    Type::new(
        "protocol.ExecuteCommandParams",
        Shape::Struct(&[99, 68, 183, 182, 422]),
    ),
    Type::slice("[]protocol.FormField", 175),
    Type::new(
        "protocol.FormField",
        Shape::Struct(&[195, 130, 394, 317, 124, 162]),
    ),
    Type::slice("[]protocol.FormAnswer", 177),
    Type::new("protocol.FormAnswer", Shape::Struct(&[195, 401])),
    Type::new(
        "protocol.FoldingRangeParams",
        Shape::Struct(&[369, 422, 280]),
    ),
    Type::map("map[string]string", 1, 1),
    Type::new(
        "packages.jsonPackage",
        Shape::Struct(&[
            26, 9, 34, 45, 15, 19, 3, 23, 24, 11, 10, 0, 2, 1, 31, 22, 16, 41, 43, 42, 44, 28, 25,
            7, 33, 46, 47, 53, 54, 18, 6, 14, 8,
        ]),
    ),
    Type::pointer("*packages.Module", 182),
    Type::new(
        "packages.Module",
        Shape::Struct(&[35, 51, 38, 49, 32, 29, 9, 20, 21, 13]),
    ),
    Type::pointer("*time.Time", 184),
    Type::new("time.Time", Shape::Time),
    Type::pointer("*packages.ModuleError", 186),
    Type::new("packages.ModuleError", Shape::Struct(&[12])),
    Type::pointer("*packagesinternal.PackageError", 188),
    Type::new(
        "packagesinternal.PackageError",
        Shape::Struct(&[27, 36, 12]),
    ),
    Type::slice("[]*packagesinternal.PackageError", 187),
    Type::new(
        "gocommand.ModuleJSON",
        Shape::Struct(&[35, 51, 52, 39, 49, 50, 32, 29, 9, 20, 21]),
    ),
    Type::pointer("*gocommand.ModuleJSON", 190),
    Type::new("protocol.HoverParams", Shape::Struct(&[369, 281, 294, 422])),
    Type::new(
        "protocol.ImplementationParams",
        Shape::Struct(&[369, 281, 294, 422, 280]),
    ),
    Type::new("protocol.InitializedParams", Shape::Struct(&[])),
    Type::new(
        "protocol.InlayHint",
        Shape::Struct(&[281, 231, 229, 377, 384, 275, 276, 119]),
    ),
    Type::slice("[]protocol.InlayHintLabelPart", 197),
    Type::new(
        "protocol.InlayHintLabelPart",
        Shape::Struct(&[400, 383, 243, 100]),
    ),
    Type::pointer("*protocol.OrPTooltipPLabel", 199),
    Type::new("protocol.OrPTooltipPLabel", Shape::Union(&[36, 1])),
    Type::pointer("*protocol.Location", 2),
    Type::new("protocol.InlayHintKind", Shape::Uint32),
    Type::pointer("*protocol.OrPTooltip_textDocument_inlayHint", 203),
    Type::new(
        "protocol.OrPTooltip_textDocument_inlayHint",
        Shape::Union(&[36, 1]),
    ),
    Type::new("protocol.InlayHintParams", Shape::Struct(&[369, 294, 422])),
    Type::new(
        "protocol.InlineCompletionParams",
        Shape::Struct(&[114, 369, 281, 294, 422]),
    ),
    Type::new(
        "protocol.InlineCompletionContext",
        Shape::Struct(&[390, 327]),
    ),
    Type::new("protocol.InlineCompletionTriggerKind", Shape::Uint32),
    Type::pointer("*protocol.SelectedCompletionInfo", 209),
    Type::new(
        "protocol.SelectedCompletionInfo",
        Shape::Struct(&[294, 366]),
    ),
    Type::new(
        "protocol.InlineValueParams",
        Shape::Struct(&[369, 294, 115, 422]),
    ),
    Type::new("protocol.InlineValueContext", Shape::Struct(&[186, 348])),
    Type::new(
        "protocol.InteractiveListEnumParams",
        Shape::Struct(&[344, 107, 293]),
    ),
    Type::new(
        "protocol.LinkedEditingRangeParams",
        Shape::Struct(&[369, 281, 294, 422]),
    ),
    Type::new(
        "protocol.MonikerParams",
        Shape::Struct(&[369, 281, 294, 422, 280]),
    ),
    Type::new(
        "protocol.ParamInitialize",
        Shape::Struct(&[290, 87, 241, 325, 326, 74, 202, 386, 422, 426]),
    ),
    Type::pointer("*protocol.ClientInfo", 217),
    Type::new("protocol.ClientInfo", Shape::Struct(&[254, 412])),
    Type::new(
        "protocol.ClientCapabilities",
        Shape::Struct(&[423, 373, 264, 420, 188, 168]),
    ),
    Type::new(
        "protocol.WorkspaceClientCapabilities",
        Shape::Struct(&[
            66, 424, 135, 136, 352, 164, 425, 108, 330, 94, 172, 206, 203, 134, 178, 374,
        ]),
    ),
    Type::pointer("*protocol.WorkspaceEditClientCapabilities", 221),
    Type::new(
        "protocol.WorkspaceEditClientCapabilities",
        Shape::Struct(&[147, 323, 170, 260, 81, 251, 341]),
    ),
    Type::slice("[]protocol.ResourceOperationKind", 223),
    Type::new("protocol.ResourceOperationKind", Shape::Text),
    Type::pointer("*protocol.FailureHandlingKind", 225),
    Type::new("protocol.FailureHandlingKind", Shape::Text),
    Type::pointer("*protocol.ChangeAnnotationsSupportOptions", 227),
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
        Shape::Struct(&[157, 312]),
    ),
    Type::pointer("*protocol.WorkspaceSymbolClientCapabilities", 231),
    Type::new(
        "protocol.WorkspaceSymbolClientCapabilities",
        Shape::Struct(&[157, 353, 357, 318]),
    ),
    Type::pointer("*protocol.ClientSymbolKindOptions", 233),
    Type::new("protocol.ClientSymbolKindOptions", Shape::Struct(&[408])),
    Type::slice("[]protocol.SymbolKind", 10),
    Type::pointer("*protocol.ClientSymbolTagOptions", 236),
    Type::new("protocol.ClientSymbolTagOptions", Shape::Struct(&[403])),
    Type::pointer("*protocol.ClientSymbolResolveOptions", 238),
    Type::new("protocol.ClientSymbolResolveOptions", Shape::Struct(&[291])),
    Type::pointer("*protocol.ExecuteCommandClientCapabilities", 240),
    Type::new(
        "protocol.ExecuteCommandClientCapabilities",
        Shape::Struct(&[157]),
    ),
    Type::pointer("*protocol.SemanticTokensWorkspaceClientCapabilities", 242),
    Type::new(
        "protocol.SemanticTokensWorkspaceClientCapabilities",
        Shape::Struct(&[307]),
    ),
    Type::pointer("*protocol.CodeLensWorkspaceClientCapabilities", 244),
    Type::new(
        "protocol.CodeLensWorkspaceClientCapabilities",
        Shape::Struct(&[307]),
    ),
    Type::pointer("*protocol.FileOperationClientCapabilities", 246),
    Type::new(
        "protocol.FileOperationClientCapabilities",
        Shape::Struct(&[157, 138, 415, 141, 417, 139, 416]),
    ),
    Type::pointer("*protocol.InlineValueWorkspaceClientCapabilities", 248),
    Type::new(
        "protocol.InlineValueWorkspaceClientCapabilities",
        Shape::Struct(&[307]),
    ),
    Type::pointer("*protocol.InlayHintWorkspaceClientCapabilities", 250),
    Type::new(
        "protocol.InlayHintWorkspaceClientCapabilities",
        Shape::Struct(&[307]),
    ),
    Type::pointer("*protocol.DiagnosticWorkspaceClientCapabilities", 252),
    Type::new(
        "protocol.DiagnosticWorkspaceClientCapabilities",
        Shape::Struct(&[307]),
    ),
    Type::pointer("*protocol.FoldingRangeWorkspaceClientCapabilities", 254),
    Type::new(
        "protocol.FoldingRangeWorkspaceClientCapabilities",
        Shape::Struct(&[307]),
    ),
    Type::pointer("*protocol.TextDocumentContentClientCapabilities", 256),
];
