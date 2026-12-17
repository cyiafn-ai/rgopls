//! Written by `tools/gofixtures` from gopls v0.24.0. Do not edit it:
//! change the tool and run it again, as `crates/lsptypes/CLAUDE.md` says.

use crate::schema::{Shape, Type};

/// Part 2 of the types.
pub const PART: [Type; 128] = [
    Type::new(
        "protocol.TextDocumentContentClientCapabilities",
        Shape::Struct(&[157]),
    ),
    Type::new(
        "protocol.TextDocumentClientCapabilities",
        Shape::Struct(&[
            354, 177, 103, 193, 337, 123, 125, 396, 200, 306, 149, 151, 89, 95, 150, 98, 185, 297,
            267, 314, 179, 329, 292, 72, 331, 240, 252, 397, 207, 204, 132, 205,
        ]),
    ),
    Type::pointer("*protocol.TextDocumentSyncClientCapabilities", 259),
    Type::new(
        "protocol.TextDocumentSyncClientCapabilities",
        Shape::Struct(&[157, 418, 419, 142]),
    ),
    Type::pointer("*protocol.TextDocumentFilterClientCapabilities", 261),
    Type::new(
        "protocol.TextDocumentFilterClientCapabilities",
        Shape::Struct(&[312]),
    ),
    Type::new(
        "protocol.CompletionClientCapabilities",
        Shape::Struct(&[157, 104, 105, 215, 118, 106]),
    ),
    Type::new(
        "protocol.ClientCompletionItemOptions",
        Shape::Struct(&[342, 102, 155, 129, 287, 358, 210, 319, 216, 233]),
    ),
    Type::slice("[]protocol.MarkupKind", 37),
    Type::pointer("*protocol.CompletionItemTagOptions", 266),
    Type::new("protocol.CompletionItemTagOptions", Shape::Struct(&[407])),
    Type::pointer("*protocol.ClientCompletionItemResolveOptions", 268),
    Type::new(
        "protocol.ClientCompletionItemResolveOptions",
        Shape::Struct(&[291]),
    ),
    Type::pointer("*protocol.ClientCompletionItemInsertTextModeOptions", 270),
    Type::new(
        "protocol.ClientCompletionItemInsertTextModeOptions",
        Shape::Struct(&[409]),
    ),
    Type::slice("[]protocol.InsertTextMode", 103),
    Type::pointer("*protocol.ClientCompletionItemOptionsKind", 273),
    Type::new(
        "protocol.ClientCompletionItemOptionsKind",
        Shape::Struct(&[410]),
    ),
    Type::slice("[]protocol.CompletionItemKind", 95),
    Type::pointer("*protocol.CompletionListCapabilities", 276),
    Type::new(
        "protocol.CompletionListCapabilities",
        Shape::Struct(&[222, 67]),
    ),
    Type::pointer("*protocol.HoverClientCapabilities", 278),
    Type::new(
        "protocol.HoverClientCapabilities",
        Shape::Struct(&[157, 111]),
    ),
    Type::pointer("*protocol.SignatureHelpClientCapabilities", 280),
    Type::new(
        "protocol.SignatureHelpClientCapabilities",
        Shape::Struct(&[157, 338, 118]),
    ),
    Type::pointer("*protocol.ClientSignatureInformationOptions", 282),
    Type::new(
        "protocol.ClientSignatureInformationOptions",
        Shape::Struct(&[155, 277, 56, 259]),
    ),
    Type::pointer("*protocol.ClientSignatureParameterInformationOptions", 284),
    Type::new(
        "protocol.ClientSignatureParameterInformationOptions",
        Shape::Struct(&[234]),
    ),
    Type::pointer("*protocol.DeclarationClientCapabilities", 286),
    Type::new(
        "protocol.DeclarationClientCapabilities",
        Shape::Struct(&[157, 239]),
    ),
    Type::pointer("*protocol.DefinitionClientCapabilities", 288),
    Type::new(
        "protocol.DefinitionClientCapabilities",
        Shape::Struct(&[157, 239]),
    ),
    Type::pointer("*protocol.TypeDefinitionClientCapabilities", 290),
    Type::new(
        "protocol.TypeDefinitionClientCapabilities",
        Shape::Struct(&[157, 239]),
    ),
    Type::pointer("*protocol.ImplementationClientCapabilities", 292),
    Type::new(
        "protocol.ImplementationClientCapabilities",
        Shape::Struct(&[157, 239]),
    ),
    Type::pointer("*protocol.ReferenceClientCapabilities", 294),
    Type::new(
        "protocol.ReferenceClientCapabilities",
        Shape::Struct(&[157]),
    ),
    Type::pointer("*protocol.DocumentHighlightClientCapabilities", 296),
    Type::new(
        "protocol.DocumentHighlightClientCapabilities",
        Shape::Struct(&[157]),
    ),
    Type::new(
        "protocol.DocumentSymbolClientCapabilities",
        Shape::Struct(&[157, 353, 191, 357, 235]),
    ),
    Type::new(
        "protocol.CodeActionClientCapabilities",
        Shape::Struct(&[157, 91, 218, 144, 122, 320, 192, 156, 359]),
    ),
    Type::new(
        "protocol.ClientCodeActionLiteralOptions",
        Shape::Struct(&[90]),
    ),
    Type::new(
        "protocol.ClientCodeActionKindOptions",
        Shape::Struct(&[406]),
    ),
    Type::pointer("*protocol.ClientCodeActionResolveOptions", 302),
    Type::new(
        "protocol.ClientCodeActionResolveOptions",
        Shape::Struct(&[291]),
    ),
    Type::pointer("*protocol.CodeActionTagOptions", 304),
    Type::new("protocol.CodeActionTagOptions", Shape::Struct(&[405])),
    Type::pointer("*protocol.CodeLensClientCapabilities", 306),
    Type::new(
        "protocol.CodeLensClientCapabilities",
        Shape::Struct(&[157, 321]),
    ),
    Type::pointer("*protocol.ClientCodeLensResolveOptions", 308),
    Type::new(
        "protocol.ClientCodeLensResolveOptions",
        Shape::Struct(&[291]),
    ),
    Type::pointer("*protocol.DocumentLinkClientCapabilities", 310),
    Type::new(
        "protocol.DocumentLinkClientCapabilities",
        Shape::Struct(&[157, 385]),
    ),
    Type::pointer("*protocol.DocumentColorClientCapabilities", 312),
    Type::new(
        "protocol.DocumentColorClientCapabilities",
        Shape::Struct(&[157]),
    ),
    Type::pointer("*protocol.DocumentFormattingClientCapabilities", 314),
    Type::new(
        "protocol.DocumentFormattingClientCapabilities",
        Shape::Struct(&[157]),
    ),
    Type::pointer("*protocol.DocumentRangeFormattingClientCapabilities", 316),
    Type::new(
        "protocol.DocumentRangeFormattingClientCapabilities",
        Shape::Struct(&[157, 301]),
    ),
    Type::pointer("*protocol.DocumentOnTypeFormattingClientCapabilities", 318),
    Type::new(
        "protocol.DocumentOnTypeFormattingClientCapabilities",
        Shape::Struct(&[157]),
    ),
    Type::pointer("*protocol.RenameClientCapabilities", 320),
    Type::new(
        "protocol.RenameClientCapabilities",
        Shape::Struct(&[157, 284, 285, 192]),
    ),
    Type::pointer("*protocol.PrepareSupportDefaultBehavior", 322),
    Type::new("protocol.PrepareSupportDefaultBehavior", Shape::Uint32),
    Type::pointer("*protocol.FoldingRangeClientCapabilities", 324),
    Type::new(
        "protocol.FoldingRangeClientCapabilities",
        Shape::Struct(&[157, 299, 238, 181, 180]),
    ),
    Type::pointer("*protocol.ClientFoldingRangeKindOptions", 326),
    Type::new(
        "protocol.ClientFoldingRangeKindOptions",
        Shape::Struct(&[411]),
    ),
    Type::slice("[]protocol.FoldingRangeKind", 328),
    Type::new("protocol.FoldingRangeKind", Shape::Text),
    Type::pointer("*protocol.ClientFoldingRangeOptions", 330),
    Type::new("protocol.ClientFoldingRangeOptions", Shape::Struct(&[96])),
    Type::pointer("*protocol.SelectionRangeClientCapabilities", 332),
    Type::new(
        "protocol.SelectionRangeClientCapabilities",
        Shape::Struct(&[157]),
    ),
    Type::new(
        "protocol.PublishDiagnosticsClientCapabilities",
        Shape::Struct(&[414, 310, 360, 93, 122]),
    ),
    Type::pointer("*protocol.ClientDiagnosticsTagOptions", 335),
    Type::new(
        "protocol.ClientDiagnosticsTagOptions",
        Shape::Struct(&[404]),
    ),
    Type::pointer("*protocol.CallHierarchyClientCapabilities", 337),
    Type::new(
        "protocol.CallHierarchyClientCapabilities",
        Shape::Struct(&[157]),
    ),
    Type::new(
        "protocol.SemanticTokensClientCapabilities",
        Shape::Struct(&[157, 316, 381, 380, 184, 273, 253, 332, 70]),
    ),
    Type::new(
        "protocol.ClientSemanticTokensRequestOptions",
        Shape::Struct(&[296, 187]),
    ),
    Type::pointer("*protocol.Or_ClientSemanticTokensRequestOptions_range", 341),
    Type::new(
        "protocol.Or_ClientSemanticTokensRequestOptions_range",
        Shape::Union(&[342, 7]),
    ),
    Type::new(
        "protocol.Lit_ClientSemanticTokensRequestOptions_range_Item1",
        Shape::Struct(&[]),
    ),
    Type::pointer("*protocol.Or_ClientSemanticTokensRequestOptions_full", 344),
    Type::new(
        "protocol.Or_ClientSemanticTokensRequestOptions_full",
        Shape::Union(&[345, 7]),
    ),
    Type::new(
        "protocol.ClientSemanticTokensRequestFullDelta",
        Shape::Struct(&[127]),
    ),
    Type::slice("[]protocol.TokenFormat", 347),
    Type::new("protocol.TokenFormat", Shape::Text),
    Type::pointer("*protocol.LinkedEditingRangeClientCapabilities", 349),
    Type::new(
        "protocol.LinkedEditingRangeClientCapabilities",
        Shape::Struct(&[157]),
    ),
    Type::pointer("*protocol.MonikerClientCapabilities", 351),
    Type::new("protocol.MonikerClientCapabilities", Shape::Struct(&[157])),
    Type::pointer("*protocol.TypeHierarchyClientCapabilities", 353),
    Type::new(
        "protocol.TypeHierarchyClientCapabilities",
        Shape::Struct(&[157]),
    ),
    Type::pointer("*protocol.InlineValueClientCapabilities", 355),
    Type::new(
        "protocol.InlineValueClientCapabilities",
        Shape::Struct(&[157]),
    ),
    Type::pointer("*protocol.InlayHintClientCapabilities", 357),
    Type::new(
        "protocol.InlayHintClientCapabilities",
        Shape::Struct(&[157, 322]),
    ),
    Type::pointer("*protocol.ClientInlayHintResolveOptions", 359),
    Type::new(
        "protocol.ClientInlayHintResolveOptions",
        Shape::Struct(&[291]),
    ),
    Type::pointer("*protocol.DiagnosticClientCapabilities", 361),
    Type::new(
        "protocol.DiagnosticClientCapabilities",
        Shape::Struct(&[157, 309, 246, 310, 360, 93, 122]),
    ),
    Type::pointer("*protocol.InlineCompletionClientCapabilities", 363),
    Type::new(
        "protocol.InlineCompletionClientCapabilities",
        Shape::Struct(&[157]),
    ),
    Type::pointer("*protocol.NotebookDocumentClientCapabilities", 365),
    Type::new(
        "protocol.NotebookDocumentClientCapabilities",
        Shape::Struct(&[355]),
    ),
    Type::new(
        "protocol.NotebookDocumentSyncClientCapabilities",
        Shape::Struct(&[157, 167]),
    ),
    Type::new(
        "protocol.WindowClientCapabilities",
        Shape::Struct(&[421, 336, 335]),
    ),
    Type::pointer("*protocol.ShowMessageRequestClientCapabilities", 369),
    Type::new(
        "protocol.ShowMessageRequestClientCapabilities",
        Shape::Struct(&[249]),
    ),
    Type::pointer("*protocol.ClientShowMessageActionItemOptions", 371),
    Type::new(
        "protocol.ClientShowMessageActionItemOptions",
        Shape::Struct(&[60]),
    ),
    Type::pointer("*protocol.ShowDocumentClientCapabilities", 373),
    Type::new(
        "protocol.ShowDocumentClientCapabilities",
        Shape::Struct(&[351]),
    ),
    Type::pointer("*protocol.GeneralClientCapabilities", 375),
    Type::new(
        "protocol.GeneralClientCapabilities",
        Shape::Struct(&[345, 308, 245, 282]),
    ),
    Type::pointer("*protocol.StaleRequestSupportOptions", 377),
    Type::new(
        "protocol.StaleRequestSupportOptions",
        Shape::Struct(&[73, 324]),
    ),
    Type::pointer("*protocol.RegularExpressionsClientCapabilities", 379),
    Type::new(
        "protocol.RegularExpressionsClientCapabilities",
        Shape::Struct(&[161, 412]),
    ),
    Type::pointer("*protocol.MarkdownClientCapabilities", 381),
    Type::new(
        "protocol.MarkdownClientCapabilities",
        Shape::Struct(&[279, 412, 62]),
    ),
    Type::slice("[]protocol.PositionEncodingKind", 383),
    Type::new("protocol.PositionEncodingKind", Shape::Text),
];
