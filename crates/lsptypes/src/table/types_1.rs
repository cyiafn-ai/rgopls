//! Written by `tools/gofixtures` from gopls v0.24.0. Do not edit it:
//! change the tool and run it again, as `crates/lsptypes/CLAUDE.md` says.

use crate::schema::{Shape, Type};

/// Part 1 of the types.
pub const PART: [Type; 128] = [
    Type::new(
        "protocol.NotebookCellArrayChange",
        Shape::Struct(&[344, 123, 75]),
    ),
    Type::slice("[]protocol.NotebookCell", 130),
    Type::new(
        "protocol.NotebookCell",
        Shape::Struct(&[225, 142, 247, 163]),
    ),
    Type::new("protocol.NotebookCellKind", Shape::Uint32),
    Type::pointer("*protocol.ExecutionSummary", 133),
    Type::new("protocol.ExecutionSummary", Shape::Struct(&[162, 347])),
    Type::slice("[]protocol.TextDocumentItem", 135),
    Type::new(
        "protocol.TextDocumentItem",
        Shape::Struct(&[396, 233, 410, 363]),
    ),
    Type::new("protocol.LanguageKind", Shape::Text),
    Type::slice("[]protocol.TextDocumentIdentifier", 14),
    Type::slice("[]protocol.NotebookDocumentCellContentChanges", 139),
    Type::new(
        "protocol.NotebookDocumentCellContentChanges",
        Shape::Struct(&[143, 81]),
    ),
    Type::new(
        "protocol.VersionedTextDocumentIdentifier",
        Shape::Struct(&[410, 396]),
    ),
    Type::slice("[]protocol.TextDocumentContentChangePartial", 142),
    Type::new(
        "protocol.TextDocumentContentChangePartial",
        Shape::Struct(&[292, 295, 363]),
    ),
    Type::pointer("*protocol.Range", 7),
    Type::pointer("*uint32", 9),
    Type::new(
        "protocol.DidChangeTextDocumentParams",
        Shape::Struct(&[369, 107]),
    ),
    Type::new("protocol.DidChangeWatchedFilesParams", Shape::Struct(&[82])),
    Type::slice("[]protocol.FileEvent", 148),
    Type::new("protocol.FileEvent", Shape::Struct(&[396, 392])),
    Type::new("protocol.FileChangeType", Shape::Uint32),
    Type::new(
        "protocol.DidChangeWorkspaceFoldersParams",
        Shape::Struct(&[160]),
    ),
    Type::new(
        "protocol.WorkspaceFoldersChangeEvent",
        Shape::Struct(&[56, 310]),
    ),
    Type::new(
        "protocol.DidCloseNotebookDocumentParams",
        Shape::Struct(&[259, 73]),
    ),
    Type::new("protocol.NotebookDocumentIdentifier", Shape::Struct(&[395])),
    Type::new("protocol.DidCloseTextDocumentParams", Shape::Struct(&[366])),
    Type::new(
        "protocol.DidOpenNotebookDocumentParams",
        Shape::Struct(&[260, 72]),
    ),
    Type::new(
        "protocol.NotebookDocument",
        Shape::Struct(&[395, 262, 410, 247, 75]),
    ),
    Type::new("protocol.DidOpenTextDocumentParams", Shape::Struct(&[368])),
    Type::new(
        "protocol.DidSaveNotebookDocumentParams",
        Shape::Struct(&[259]),
    ),
    Type::new(
        "protocol.DidSaveTextDocumentParams",
        Shape::Struct(&[366, 364]),
    ),
    Type::new(
        "protocol.DocumentColorParams",
        Shape::Struct(&[366, 419, 277]),
    ),
    Type::new(
        "protocol.DocumentDiagnosticParams",
        Shape::Struct(&[366, 194, 285, 419, 277]),
    ),
    Type::new(
        "protocol.DocumentFormattingParams",
        Shape::Struct(&[366, 269, 419]),
    ),
    Type::new(
        "protocol.FormattingOptions",
        Shape::Struct(&[353, 208, 390, 206, 389]),
    ),
    Type::new(
        "protocol.DocumentHighlightParams",
        Shape::Struct(&[366, 278, 291, 419, 277]),
    ),
    Type::new(
        "protocol.DocumentLink",
        Shape::Struct(&[291, 362, 379, 116]),
    ),
    Type::new(
        "protocol.DocumentLinkParams",
        Shape::Struct(&[366, 419, 277]),
    ),
    Type::new(
        "protocol.DocumentOnTypeFormattingParams",
        Shape::Struct(&[366, 278, 76, 269]),
    ),
    Type::new(
        "protocol.DocumentRangeFormattingParams",
        Shape::Struct(&[366, 291, 269, 419]),
    ),
    Type::new(
        "protocol.DocumentRangesFormattingParams",
        Shape::Struct(&[366, 297, 269, 419]),
    ),
    Type::slice("[]protocol.Range", 7),
    Type::new(
        "protocol.DocumentSymbolParams",
        Shape::Struct(&[366, 419, 277]),
    ),
    Type::new(
        "protocol.ExecuteCommandParams",
        Shape::Struct(&[96, 65, 180, 179, 419]),
    ),
    Type::slice("[]protocol.FormField", 174),
    Type::new(
        "protocol.FormField",
        Shape::Struct(&[192, 127, 391, 314, 121, 159]),
    ),
    Type::slice("[]protocol.FormAnswer", 176),
    Type::new("protocol.FormAnswer", Shape::Struct(&[192, 398])),
    Type::new(
        "protocol.FoldingRangeParams",
        Shape::Struct(&[366, 419, 277]),
    ),
    Type::map("map[string]string", 2, 2),
    Type::new(
        "packages.jsonPackage",
        Shape::Struct(&[
            25, 9, 32, 42, 15, 18, 3, 22, 23, 11, 10, 0, 2, 1, 29, 21, 16, 38, 40, 39, 41, 27, 24,
            7, 31, 43, 44, 50, 51, 17, 6, 14, 8,
        ]),
    ),
    Type::pointer("*packages.Module", 181),
    Type::new(
        "packages.Module",
        Shape::Struct(&[33, 48, 36, 46, 30, 28, 9, 19, 20, 13]),
    ),
    Type::pointer("*time.Time", 183),
    Type::new("time.Time", Shape::Time),
    Type::pointer("*packages.ModuleError", 185),
    Type::new("packages.ModuleError", Shape::Struct(&[12])),
    Type::pointer("*packagesinternal.PackageError", 187),
    Type::new(
        "packagesinternal.PackageError",
        Shape::Struct(&[26, 34, 12]),
    ),
    Type::slice("[]*packagesinternal.PackageError", 186),
    Type::new(
        "gocommand.ModuleJSON",
        Shape::Struct(&[33, 48, 49, 37, 46, 47, 30, 28, 9, 19, 20]),
    ),
    Type::pointer("*gocommand.ModuleJSON", 189),
    Type::new("protocol.HoverParams", Shape::Struct(&[366, 278, 291, 419])),
    Type::new(
        "protocol.ImplementationParams",
        Shape::Struct(&[366, 278, 291, 419, 277]),
    ),
    Type::new("protocol.InitializedParams", Shape::Struct(&[])),
    Type::new(
        "protocol.InlayHint",
        Shape::Struct(&[278, 228, 226, 374, 381, 272, 273, 116]),
    ),
    Type::slice("[]protocol.InlayHintLabelPart", 196),
    Type::new(
        "protocol.InlayHintLabelPart",
        Shape::Struct(&[397, 380, 240, 97]),
    ),
    Type::pointer("*protocol.OrPTooltipPLabel", 198),
    Type::new("protocol.OrPTooltipPLabel", Shape::Union(&[34, 2])),
    Type::pointer("*protocol.Location", 40),
    Type::new("protocol.InlayHintKind", Shape::Uint32),
    Type::pointer("*protocol.OrPTooltip_textDocument_inlayHint", 202),
    Type::new(
        "protocol.OrPTooltip_textDocument_inlayHint",
        Shape::Union(&[34, 2]),
    ),
    Type::new("protocol.InlayHintParams", Shape::Struct(&[366, 291, 419])),
    Type::new(
        "protocol.InlineCompletionParams",
        Shape::Struct(&[111, 366, 278, 291, 419]),
    ),
    Type::new(
        "protocol.InlineCompletionContext",
        Shape::Struct(&[387, 324]),
    ),
    Type::new("protocol.InlineCompletionTriggerKind", Shape::Uint32),
    Type::pointer("*protocol.SelectedCompletionInfo", 208),
    Type::new(
        "protocol.SelectedCompletionInfo",
        Shape::Struct(&[291, 363]),
    ),
    Type::new(
        "protocol.InlineValueParams",
        Shape::Struct(&[366, 291, 112, 419]),
    ),
    Type::new("protocol.InlineValueContext", Shape::Struct(&[183, 345])),
    Type::new(
        "protocol.InteractiveListEnumParams",
        Shape::Struct(&[341, 104, 290]),
    ),
    Type::new(
        "protocol.LinkedEditingRangeParams",
        Shape::Struct(&[366, 278, 291, 419]),
    ),
    Type::new(
        "protocol.MonikerParams",
        Shape::Struct(&[366, 278, 291, 419, 277]),
    ),
    Type::new(
        "protocol.ParamInitialize",
        Shape::Struct(&[287, 84, 238, 322, 323, 71, 199, 383, 419, 423]),
    ),
    Type::pointer("*protocol.ClientInfo", 216),
    Type::new("protocol.ClientInfo", Shape::Struct(&[251, 409])),
    Type::new(
        "protocol.ClientCapabilities",
        Shape::Struct(&[420, 370, 261, 417, 185, 165]),
    ),
    Type::new(
        "protocol.WorkspaceClientCapabilities",
        Shape::Struct(&[
            63, 421, 132, 133, 349, 161, 422, 105, 327, 91, 169, 203, 200, 131, 175, 371,
        ]),
    ),
    Type::pointer("*protocol.WorkspaceEditClientCapabilities", 220),
    Type::new(
        "protocol.WorkspaceEditClientCapabilities",
        Shape::Struct(&[144, 320, 167, 257, 78, 248, 338]),
    ),
    Type::slice("[]protocol.ResourceOperationKind", 222),
    Type::new("protocol.ResourceOperationKind", Shape::Text),
    Type::pointer("*protocol.FailureHandlingKind", 224),
    Type::new("protocol.FailureHandlingKind", Shape::Text),
    Type::pointer("*protocol.ChangeAnnotationsSupportOptions", 226),
    Type::new(
        "protocol.ChangeAnnotationsSupportOptions",
        Shape::Struct(&[187]),
    ),
    Type::new(
        "protocol.DidChangeConfigurationClientCapabilities",
        Shape::Struct(&[154]),
    ),
    Type::new(
        "protocol.DidChangeWatchedFilesClientCapabilities",
        Shape::Struct(&[154, 309]),
    ),
    Type::pointer("*protocol.WorkspaceSymbolClientCapabilities", 230),
    Type::new(
        "protocol.WorkspaceSymbolClientCapabilities",
        Shape::Struct(&[154, 350, 354, 315]),
    ),
    Type::pointer("*protocol.ClientSymbolKindOptions", 232),
    Type::new("protocol.ClientSymbolKindOptions", Shape::Struct(&[405])),
    Type::slice("[]protocol.SymbolKind", 3),
    Type::pointer("*protocol.ClientSymbolTagOptions", 235),
    Type::new("protocol.ClientSymbolTagOptions", Shape::Struct(&[400])),
    Type::pointer("*protocol.ClientSymbolResolveOptions", 237),
    Type::new("protocol.ClientSymbolResolveOptions", Shape::Struct(&[288])),
    Type::pointer("*protocol.ExecuteCommandClientCapabilities", 239),
    Type::new(
        "protocol.ExecuteCommandClientCapabilities",
        Shape::Struct(&[154]),
    ),
    Type::pointer("*protocol.SemanticTokensWorkspaceClientCapabilities", 241),
    Type::new(
        "protocol.SemanticTokensWorkspaceClientCapabilities",
        Shape::Struct(&[304]),
    ),
    Type::pointer("*protocol.CodeLensWorkspaceClientCapabilities", 243),
    Type::new(
        "protocol.CodeLensWorkspaceClientCapabilities",
        Shape::Struct(&[304]),
    ),
    Type::pointer("*protocol.FileOperationClientCapabilities", 245),
    Type::new(
        "protocol.FileOperationClientCapabilities",
        Shape::Struct(&[154, 135, 412, 138, 414, 136, 413]),
    ),
    Type::pointer("*protocol.InlineValueWorkspaceClientCapabilities", 247),
    Type::new(
        "protocol.InlineValueWorkspaceClientCapabilities",
        Shape::Struct(&[304]),
    ),
    Type::pointer("*protocol.InlayHintWorkspaceClientCapabilities", 249),
    Type::new(
        "protocol.InlayHintWorkspaceClientCapabilities",
        Shape::Struct(&[304]),
    ),
    Type::pointer("*protocol.DiagnosticWorkspaceClientCapabilities", 251),
    Type::new(
        "protocol.DiagnosticWorkspaceClientCapabilities",
        Shape::Struct(&[304]),
    ),
    Type::pointer("*protocol.FoldingRangeWorkspaceClientCapabilities", 253),
    Type::new(
        "protocol.FoldingRangeWorkspaceClientCapabilities",
        Shape::Struct(&[304]),
    ),
    Type::pointer("*protocol.TextDocumentContentClientCapabilities", 255),
    Type::new(
        "protocol.TextDocumentContentClientCapabilities",
        Shape::Struct(&[154]),
    ),
];
