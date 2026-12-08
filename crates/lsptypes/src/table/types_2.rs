//! Written by `tools/gofixtures` from gopls v0.24.0. Do not edit it:
//! change the tool and run it again, as `crates/lsptypes/CLAUDE.md` says.

use crate::schema::{Shape, Type};

/// Part 2 of the types.
pub const PART: [Type; 128] = [
    Type::pointer("*protocol.HoverClientCapabilities", 257),
    Type::new(
        "protocol.HoverClientCapabilities",
        Shape::Struct(&[105, 59]),
    ),
    Type::pointer("*protocol.SignatureHelpClientCapabilities", 259),
    Type::new(
        "protocol.SignatureHelpClientCapabilities",
        Shape::Struct(&[105, 284, 66]),
    ),
    Type::pointer("*protocol.ClientSignatureInformationOptions", 261),
    Type::new(
        "protocol.ClientSignatureInformationOptions",
        Shape::Struct(&[103, 223, 5, 205]),
    ),
    Type::pointer("*protocol.ClientSignatureParameterInformationOptions", 263),
    Type::new(
        "protocol.ClientSignatureParameterInformationOptions",
        Shape::Struct(&[180]),
    ),
    Type::pointer("*protocol.DeclarationClientCapabilities", 265),
    Type::new(
        "protocol.DeclarationClientCapabilities",
        Shape::Struct(&[105, 185]),
    ),
    Type::pointer("*protocol.DefinitionClientCapabilities", 267),
    Type::new(
        "protocol.DefinitionClientCapabilities",
        Shape::Struct(&[105, 185]),
    ),
    Type::pointer("*protocol.TypeDefinitionClientCapabilities", 269),
    Type::new(
        "protocol.TypeDefinitionClientCapabilities",
        Shape::Struct(&[105, 185]),
    ),
    Type::pointer("*protocol.ImplementationClientCapabilities", 271),
    Type::new(
        "protocol.ImplementationClientCapabilities",
        Shape::Struct(&[105, 185]),
    ),
    Type::pointer("*protocol.ReferenceClientCapabilities", 273),
    Type::new(
        "protocol.ReferenceClientCapabilities",
        Shape::Struct(&[105]),
    ),
    Type::pointer("*protocol.DocumentHighlightClientCapabilities", 275),
    Type::new(
        "protocol.DocumentHighlightClientCapabilities",
        Shape::Struct(&[105]),
    ),
    Type::new(
        "protocol.DocumentSymbolClientCapabilities",
        Shape::Struct(&[105, 299, 137, 303, 181]),
    ),
    Type::new(
        "protocol.CodeActionClientCapabilities",
        Shape::Struct(&[105, 39, 164, 92, 70, 266, 138, 104, 305]),
    ),
    Type::new(
        "protocol.ClientCodeActionLiteralOptions",
        Shape::Struct(&[38]),
    ),
    Type::new(
        "protocol.ClientCodeActionKindOptions",
        Shape::Struct(&[352]),
    ),
    Type::pointer("*protocol.ClientCodeActionResolveOptions", 281),
    Type::new(
        "protocol.ClientCodeActionResolveOptions",
        Shape::Struct(&[237]),
    ),
    Type::pointer("*protocol.CodeActionTagOptions", 283),
    Type::new("protocol.CodeActionTagOptions", Shape::Struct(&[351])),
    Type::pointer("*protocol.CodeLensClientCapabilities", 285),
    Type::new(
        "protocol.CodeLensClientCapabilities",
        Shape::Struct(&[105, 267]),
    ),
    Type::pointer("*protocol.ClientCodeLensResolveOptions", 287),
    Type::new(
        "protocol.ClientCodeLensResolveOptions",
        Shape::Struct(&[237]),
    ),
    Type::pointer("*protocol.DocumentLinkClientCapabilities", 289),
    Type::new(
        "protocol.DocumentLinkClientCapabilities",
        Shape::Struct(&[105, 331]),
    ),
    Type::pointer("*protocol.DocumentColorClientCapabilities", 291),
    Type::new(
        "protocol.DocumentColorClientCapabilities",
        Shape::Struct(&[105]),
    ),
    Type::pointer("*protocol.DocumentFormattingClientCapabilities", 293),
    Type::new(
        "protocol.DocumentFormattingClientCapabilities",
        Shape::Struct(&[105]),
    ),
    Type::pointer("*protocol.DocumentRangeFormattingClientCapabilities", 295),
    Type::new(
        "protocol.DocumentRangeFormattingClientCapabilities",
        Shape::Struct(&[105, 247]),
    ),
    Type::pointer("*protocol.DocumentOnTypeFormattingClientCapabilities", 297),
    Type::new(
        "protocol.DocumentOnTypeFormattingClientCapabilities",
        Shape::Struct(&[105]),
    ),
    Type::pointer("*protocol.RenameClientCapabilities", 299),
    Type::new(
        "protocol.RenameClientCapabilities",
        Shape::Struct(&[105, 230, 231, 138]),
    ),
    Type::pointer("*protocol.PrepareSupportDefaultBehavior", 301),
    Type::new("protocol.PrepareSupportDefaultBehavior", Shape::Uint32),
    Type::pointer("*protocol.FoldingRangeClientCapabilities", 303),
    Type::new(
        "protocol.FoldingRangeClientCapabilities",
        Shape::Struct(&[105, 245, 184, 127, 126]),
    ),
    Type::pointer("*protocol.ClientFoldingRangeKindOptions", 305),
    Type::new(
        "protocol.ClientFoldingRangeKindOptions",
        Shape::Struct(&[357]),
    ),
    Type::slice("[]protocol.FoldingRangeKind", 307),
    Type::new("protocol.FoldingRangeKind", Shape::Text),
    Type::pointer("*protocol.ClientFoldingRangeOptions", 309),
    Type::new("protocol.ClientFoldingRangeOptions", Shape::Struct(&[44])),
    Type::pointer("*protocol.SelectionRangeClientCapabilities", 311),
    Type::new(
        "protocol.SelectionRangeClientCapabilities",
        Shape::Struct(&[105]),
    ),
    Type::new(
        "protocol.PublishDiagnosticsClientCapabilities",
        Shape::Struct(&[360, 257, 306, 41, 70]),
    ),
    Type::pointer("*protocol.ClientDiagnosticsTagOptions", 314),
    Type::new(
        "protocol.ClientDiagnosticsTagOptions",
        Shape::Struct(&[350]),
    ),
    Type::pointer("*protocol.CallHierarchyClientCapabilities", 316),
    Type::new(
        "protocol.CallHierarchyClientCapabilities",
        Shape::Struct(&[105]),
    ),
    Type::new(
        "protocol.SemanticTokensClientCapabilities",
        Shape::Struct(&[105, 262, 327, 326, 130, 219, 199, 278, 18]),
    ),
    Type::new(
        "protocol.ClientSemanticTokensRequestOptions",
        Shape::Struct(&[242, 133]),
    ),
    Type::pointer("*protocol.Or_ClientSemanticTokensRequestOptions_range", 320),
    Type::new(
        "protocol.Or_ClientSemanticTokensRequestOptions_range",
        Shape::Union(&[321, 33]),
    ),
    Type::new(
        "protocol.Lit_ClientSemanticTokensRequestOptions_range_Item1",
        Shape::Struct(&[]),
    ),
    Type::pointer("*protocol.Or_ClientSemanticTokensRequestOptions_full", 323),
    Type::new(
        "protocol.Or_ClientSemanticTokensRequestOptions_full",
        Shape::Union(&[324, 33]),
    ),
    Type::new(
        "protocol.ClientSemanticTokensRequestFullDelta",
        Shape::Struct(&[75]),
    ),
    Type::slice("[]protocol.TokenFormat", 326),
    Type::new("protocol.TokenFormat", Shape::Text),
    Type::pointer("*protocol.LinkedEditingRangeClientCapabilities", 328),
    Type::new(
        "protocol.LinkedEditingRangeClientCapabilities",
        Shape::Struct(&[105]),
    ),
    Type::pointer("*protocol.MonikerClientCapabilities", 330),
    Type::new("protocol.MonikerClientCapabilities", Shape::Struct(&[105])),
    Type::pointer("*protocol.TypeHierarchyClientCapabilities", 332),
    Type::new(
        "protocol.TypeHierarchyClientCapabilities",
        Shape::Struct(&[105]),
    ),
    Type::pointer("*protocol.InlineValueClientCapabilities", 334),
    Type::new(
        "protocol.InlineValueClientCapabilities",
        Shape::Struct(&[105]),
    ),
    Type::pointer("*protocol.InlayHintClientCapabilities", 336),
    Type::new(
        "protocol.InlayHintClientCapabilities",
        Shape::Struct(&[105, 268]),
    ),
    Type::pointer("*protocol.ClientInlayHintResolveOptions", 338),
    Type::new(
        "protocol.ClientInlayHintResolveOptions",
        Shape::Struct(&[237]),
    ),
    Type::pointer("*protocol.DiagnosticClientCapabilities", 340),
    Type::new(
        "protocol.DiagnosticClientCapabilities",
        Shape::Struct(&[105, 255, 192, 257, 306, 41, 70]),
    ),
    Type::pointer("*protocol.InlineCompletionClientCapabilities", 342),
    Type::new(
        "protocol.InlineCompletionClientCapabilities",
        Shape::Struct(&[105]),
    ),
    Type::pointer("*protocol.NotebookDocumentClientCapabilities", 344),
    Type::new(
        "protocol.NotebookDocumentClientCapabilities",
        Shape::Struct(&[301]),
    ),
    Type::new(
        "protocol.NotebookDocumentSyncClientCapabilities",
        Shape::Struct(&[105, 115]),
    ),
    Type::new(
        "protocol.WindowClientCapabilities",
        Shape::Struct(&[367, 282, 281]),
    ),
    Type::pointer("*protocol.ShowMessageRequestClientCapabilities", 348),
    Type::new(
        "protocol.ShowMessageRequestClientCapabilities",
        Shape::Struct(&[195]),
    ),
    Type::pointer("*protocol.ClientShowMessageActionItemOptions", 350),
    Type::new(
        "protocol.ClientShowMessageActionItemOptions",
        Shape::Struct(&[9]),
    ),
    Type::pointer("*protocol.ShowDocumentClientCapabilities", 352),
    Type::new(
        "protocol.ShowDocumentClientCapabilities",
        Shape::Struct(&[297]),
    ),
    Type::pointer("*protocol.GeneralClientCapabilities", 354),
    Type::new(
        "protocol.GeneralClientCapabilities",
        Shape::Struct(&[291, 254, 191, 228]),
    ),
    Type::pointer("*protocol.StaleRequestSupportOptions", 356),
    Type::new(
        "protocol.StaleRequestSupportOptions",
        Shape::Struct(&[21, 270]),
    ),
    Type::pointer("*protocol.RegularExpressionsClientCapabilities", 358),
    Type::new(
        "protocol.RegularExpressionsClientCapabilities",
        Shape::Struct(&[109, 358]),
    ),
    Type::pointer("*protocol.MarkdownClientCapabilities", 360),
    Type::new(
        "protocol.MarkdownClientCapabilities",
        Shape::Struct(&[225, 358, 11]),
    ),
    Type::slice("[]protocol.PositionEncodingKind", 362),
    Type::new("protocol.PositionEncodingKind", Shape::Text),
    Type::pointer("*protocol.TraceValue", 364),
    Type::new("protocol.TraceValue", Shape::Text),
    Type::new(
        "protocol.PrepareRenameParams",
        Shape::Struct(&[315, 227, 240, 368]),
    ),
    Type::new("protocol.ProgressParams", Shape::Struct(&[325, 347])),
    Type::new(
        "protocol.ReferenceParams",
        Shape::Struct(&[64, 315, 227, 240, 368, 226]),
    ),
    Type::new("protocol.ReferenceContext", Shape::Struct(&[147])),
    Type::new("protocol.RenameFilesParams", Shape::Struct(&[121])),
    Type::slice("[]protocol.FileRename", 371),
    Type::new("protocol.FileRename", Shape::Struct(&[212, 204])),
    Type::new(
        "protocol.RenameParams",
        Shape::Struct(&[202, 315, 227, 240, 368]),
    ),
    Type::new(
        "protocol.SelectionRangeParams",
        Shape::Struct(&[315, 229, 368, 226]),
    ),
    Type::slice("[]protocol.Position", 8),
    Type::new(
        "protocol.SemanticTokensDeltaParams",
        Shape::Struct(&[315, 234, 368, 226]),
    ),
    Type::new(
        "protocol.SemanticTokensParams",
        Shape::Struct(&[315, 368, 226]),
    ),
    Type::new(
        "protocol.SemanticTokensRangeParams",
        Shape::Struct(&[315, 240, 368, 226]),
    ),
    Type::new("protocol.SetTraceParams", Shape::Struct(&[348])),
    Type::new(
        "protocol.SignatureHelpParams",
        Shape::Struct(&[65, 315, 227, 240, 368]),
    ),
    Type::pointer("*protocol.SignatureHelpContext", 381),
    Type::new(
        "protocol.SignatureHelpContext",
        Shape::Struct(&[337, 333, 165, 7]),
    ),
    Type::new("protocol.SignatureHelpTriggerKind", Shape::Uint32),
    Type::pointer("*protocol.SignatureHelp", 384),
];
