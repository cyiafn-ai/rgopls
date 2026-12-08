//! Written by `tools/gofixtures` from gopls v0.24.0. Do not edit it:
//! change the tool and run it again, as `crates/lsptypes/CLAUDE.md` says.

use crate::schema::{Shape, Type};

/// Part 2 of the types.
pub const PART: [Type; 128] = [
    Type::new(
        "protocol.ClientCompletionItemInsertTextModeOptions",
        Shape::Struct(&[358]),
    ),
    Type::slice("[]protocol.InsertTextMode", 102),
    Type::pointer("*protocol.ClientCompletionItemOptionsKind", 259),
    Type::new(
        "protocol.ClientCompletionItemOptionsKind",
        Shape::Struct(&[359]),
    ),
    Type::slice("[]protocol.CompletionItemKind", 94),
    Type::pointer("*protocol.CompletionListCapabilities", 262),
    Type::new(
        "protocol.CompletionListCapabilities",
        Shape::Struct(&[171, 16]),
    ),
    Type::pointer("*protocol.HoverClientCapabilities", 264),
    Type::new(
        "protocol.HoverClientCapabilities",
        Shape::Struct(&[106, 60]),
    ),
    Type::pointer("*protocol.SignatureHelpClientCapabilities", 266),
    Type::new(
        "protocol.SignatureHelpClientCapabilities",
        Shape::Struct(&[106, 287, 67]),
    ),
    Type::pointer("*protocol.ClientSignatureInformationOptions", 268),
    Type::new(
        "protocol.ClientSignatureInformationOptions",
        Shape::Struct(&[104, 226, 5, 208]),
    ),
    Type::pointer("*protocol.ClientSignatureParameterInformationOptions", 270),
    Type::new(
        "protocol.ClientSignatureParameterInformationOptions",
        Shape::Struct(&[183]),
    ),
    Type::pointer("*protocol.DeclarationClientCapabilities", 272),
    Type::new(
        "protocol.DeclarationClientCapabilities",
        Shape::Struct(&[106, 188]),
    ),
    Type::pointer("*protocol.DefinitionClientCapabilities", 274),
    Type::new(
        "protocol.DefinitionClientCapabilities",
        Shape::Struct(&[106, 188]),
    ),
    Type::pointer("*protocol.TypeDefinitionClientCapabilities", 276),
    Type::new(
        "protocol.TypeDefinitionClientCapabilities",
        Shape::Struct(&[106, 188]),
    ),
    Type::pointer("*protocol.ImplementationClientCapabilities", 278),
    Type::new(
        "protocol.ImplementationClientCapabilities",
        Shape::Struct(&[106, 188]),
    ),
    Type::pointer("*protocol.ReferenceClientCapabilities", 280),
    Type::new(
        "protocol.ReferenceClientCapabilities",
        Shape::Struct(&[106]),
    ),
    Type::pointer("*protocol.DocumentHighlightClientCapabilities", 282),
    Type::new(
        "protocol.DocumentHighlightClientCapabilities",
        Shape::Struct(&[106]),
    ),
    Type::new(
        "protocol.DocumentSymbolClientCapabilities",
        Shape::Struct(&[106, 302, 140, 306, 184]),
    ),
    Type::new(
        "protocol.CodeActionClientCapabilities",
        Shape::Struct(&[106, 40, 167, 93, 71, 269, 141, 105, 308]),
    ),
    Type::new(
        "protocol.ClientCodeActionLiteralOptions",
        Shape::Struct(&[39]),
    ),
    Type::new(
        "protocol.ClientCodeActionKindOptions",
        Shape::Struct(&[355]),
    ),
    Type::pointer("*protocol.ClientCodeActionResolveOptions", 288),
    Type::new(
        "protocol.ClientCodeActionResolveOptions",
        Shape::Struct(&[240]),
    ),
    Type::pointer("*protocol.CodeActionTagOptions", 290),
    Type::new("protocol.CodeActionTagOptions", Shape::Struct(&[354])),
    Type::pointer("*protocol.CodeLensClientCapabilities", 292),
    Type::new(
        "protocol.CodeLensClientCapabilities",
        Shape::Struct(&[106, 270]),
    ),
    Type::pointer("*protocol.ClientCodeLensResolveOptions", 294),
    Type::new(
        "protocol.ClientCodeLensResolveOptions",
        Shape::Struct(&[240]),
    ),
    Type::pointer("*protocol.DocumentLinkClientCapabilities", 296),
    Type::new(
        "protocol.DocumentLinkClientCapabilities",
        Shape::Struct(&[106, 334]),
    ),
    Type::pointer("*protocol.DocumentColorClientCapabilities", 298),
    Type::new(
        "protocol.DocumentColorClientCapabilities",
        Shape::Struct(&[106]),
    ),
    Type::pointer("*protocol.DocumentFormattingClientCapabilities", 300),
    Type::new(
        "protocol.DocumentFormattingClientCapabilities",
        Shape::Struct(&[106]),
    ),
    Type::pointer("*protocol.DocumentRangeFormattingClientCapabilities", 302),
    Type::new(
        "protocol.DocumentRangeFormattingClientCapabilities",
        Shape::Struct(&[106, 250]),
    ),
    Type::pointer("*protocol.DocumentOnTypeFormattingClientCapabilities", 304),
    Type::new(
        "protocol.DocumentOnTypeFormattingClientCapabilities",
        Shape::Struct(&[106]),
    ),
    Type::pointer("*protocol.RenameClientCapabilities", 306),
    Type::new(
        "protocol.RenameClientCapabilities",
        Shape::Struct(&[106, 233, 234, 141]),
    ),
    Type::pointer("*protocol.PrepareSupportDefaultBehavior", 308),
    Type::new("protocol.PrepareSupportDefaultBehavior", Shape::Uint32),
    Type::pointer("*protocol.FoldingRangeClientCapabilities", 310),
    Type::new(
        "protocol.FoldingRangeClientCapabilities",
        Shape::Struct(&[106, 248, 187, 130, 129]),
    ),
    Type::pointer("*protocol.ClientFoldingRangeKindOptions", 312),
    Type::new(
        "protocol.ClientFoldingRangeKindOptions",
        Shape::Struct(&[360]),
    ),
    Type::slice("[]protocol.FoldingRangeKind", 314),
    Type::new("protocol.FoldingRangeKind", Shape::Text),
    Type::pointer("*protocol.ClientFoldingRangeOptions", 316),
    Type::new("protocol.ClientFoldingRangeOptions", Shape::Struct(&[45])),
    Type::pointer("*protocol.SelectionRangeClientCapabilities", 318),
    Type::new(
        "protocol.SelectionRangeClientCapabilities",
        Shape::Struct(&[106]),
    ),
    Type::new(
        "protocol.PublishDiagnosticsClientCapabilities",
        Shape::Struct(&[363, 259, 309, 42, 71]),
    ),
    Type::pointer("*protocol.ClientDiagnosticsTagOptions", 321),
    Type::new(
        "protocol.ClientDiagnosticsTagOptions",
        Shape::Struct(&[353]),
    ),
    Type::pointer("*protocol.CallHierarchyClientCapabilities", 323),
    Type::new(
        "protocol.CallHierarchyClientCapabilities",
        Shape::Struct(&[106]),
    ),
    Type::new(
        "protocol.SemanticTokensClientCapabilities",
        Shape::Struct(&[106, 265, 330, 329, 133, 222, 202, 281, 19]),
    ),
    Type::new(
        "protocol.ClientSemanticTokensRequestOptions",
        Shape::Struct(&[245, 136]),
    ),
    Type::pointer("*protocol.Or_ClientSemanticTokensRequestOptions_range", 327),
    Type::new(
        "protocol.Or_ClientSemanticTokensRequestOptions_range",
        Shape::Union(&[328, 18]),
    ),
    Type::new(
        "protocol.Lit_ClientSemanticTokensRequestOptions_range_Item1",
        Shape::Struct(&[]),
    ),
    Type::pointer("*protocol.Or_ClientSemanticTokensRequestOptions_full", 330),
    Type::new(
        "protocol.Or_ClientSemanticTokensRequestOptions_full",
        Shape::Union(&[331, 18]),
    ),
    Type::new(
        "protocol.ClientSemanticTokensRequestFullDelta",
        Shape::Struct(&[76]),
    ),
    Type::slice("[]protocol.TokenFormat", 333),
    Type::new("protocol.TokenFormat", Shape::Text),
    Type::pointer("*protocol.LinkedEditingRangeClientCapabilities", 335),
    Type::new(
        "protocol.LinkedEditingRangeClientCapabilities",
        Shape::Struct(&[106]),
    ),
    Type::pointer("*protocol.MonikerClientCapabilities", 337),
    Type::new("protocol.MonikerClientCapabilities", Shape::Struct(&[106])),
    Type::pointer("*protocol.TypeHierarchyClientCapabilities", 339),
    Type::new(
        "protocol.TypeHierarchyClientCapabilities",
        Shape::Struct(&[106]),
    ),
    Type::pointer("*protocol.InlineValueClientCapabilities", 341),
    Type::new(
        "protocol.InlineValueClientCapabilities",
        Shape::Struct(&[106]),
    ),
    Type::pointer("*protocol.InlayHintClientCapabilities", 343),
    Type::new(
        "protocol.InlayHintClientCapabilities",
        Shape::Struct(&[106, 271]),
    ),
    Type::pointer("*protocol.ClientInlayHintResolveOptions", 345),
    Type::new(
        "protocol.ClientInlayHintResolveOptions",
        Shape::Struct(&[240]),
    ),
    Type::pointer("*protocol.DiagnosticClientCapabilities", 347),
    Type::new(
        "protocol.DiagnosticClientCapabilities",
        Shape::Struct(&[106, 258, 195, 259, 309, 42, 71]),
    ),
    Type::pointer("*protocol.InlineCompletionClientCapabilities", 349),
    Type::new(
        "protocol.InlineCompletionClientCapabilities",
        Shape::Struct(&[106]),
    ),
    Type::pointer("*protocol.NotebookDocumentClientCapabilities", 351),
    Type::new(
        "protocol.NotebookDocumentClientCapabilities",
        Shape::Struct(&[304]),
    ),
    Type::new(
        "protocol.NotebookDocumentSyncClientCapabilities",
        Shape::Struct(&[106, 116]),
    ),
    Type::new(
        "protocol.WindowClientCapabilities",
        Shape::Struct(&[370, 285, 284]),
    ),
    Type::pointer("*protocol.ShowMessageRequestClientCapabilities", 355),
    Type::new(
        "protocol.ShowMessageRequestClientCapabilities",
        Shape::Struct(&[198]),
    ),
    Type::pointer("*protocol.ClientShowMessageActionItemOptions", 357),
    Type::new(
        "protocol.ClientShowMessageActionItemOptions",
        Shape::Struct(&[9]),
    ),
    Type::pointer("*protocol.ShowDocumentClientCapabilities", 359),
    Type::new(
        "protocol.ShowDocumentClientCapabilities",
        Shape::Struct(&[300]),
    ),
    Type::pointer("*protocol.GeneralClientCapabilities", 361),
    Type::new(
        "protocol.GeneralClientCapabilities",
        Shape::Struct(&[294, 257, 194, 231]),
    ),
    Type::pointer("*protocol.StaleRequestSupportOptions", 363),
    Type::new(
        "protocol.StaleRequestSupportOptions",
        Shape::Struct(&[22, 273]),
    ),
    Type::pointer("*protocol.RegularExpressionsClientCapabilities", 365),
    Type::new(
        "protocol.RegularExpressionsClientCapabilities",
        Shape::Struct(&[110, 361]),
    ),
    Type::pointer("*protocol.MarkdownClientCapabilities", 367),
    Type::new(
        "protocol.MarkdownClientCapabilities",
        Shape::Struct(&[228, 361, 11]),
    ),
    Type::slice("[]protocol.PositionEncodingKind", 369),
    Type::new("protocol.PositionEncodingKind", Shape::Text),
    Type::pointer("*protocol.TraceValue", 371),
    Type::new("protocol.TraceValue", Shape::Text),
    Type::new(
        "protocol.PrepareRenameParams",
        Shape::Struct(&[318, 230, 243, 371]),
    ),
    Type::new("protocol.ProgressParams", Shape::Struct(&[328, 350])),
    Type::new(
        "protocol.ReferenceParams",
        Shape::Struct(&[65, 318, 230, 243, 371, 229]),
    ),
    Type::new("protocol.ReferenceContext", Shape::Struct(&[150])),
    Type::new("protocol.RenameFilesParams", Shape::Struct(&[124])),
    Type::slice("[]protocol.FileRename", 378),
    Type::new("protocol.FileRename", Shape::Struct(&[215, 207])),
    Type::new(
        "protocol.RenameParams",
        Shape::Struct(&[205, 318, 230, 243, 371]),
    ),
    Type::new(
        "protocol.SelectionRangeParams",
        Shape::Struct(&[318, 232, 371, 229]),
    ),
    Type::slice("[]protocol.Position", 8),
    Type::new(
        "protocol.SemanticTokensDeltaParams",
        Shape::Struct(&[318, 237, 371, 229]),
    ),
    Type::new(
        "protocol.SemanticTokensParams",
        Shape::Struct(&[318, 371, 229]),
    ),
];
