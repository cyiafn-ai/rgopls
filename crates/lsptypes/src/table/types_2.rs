//! Written by `tools/gofixtures` from gopls v0.24.0. Do not edit it:
//! change the tool and run it again, as `crates/lsptypes/CLAUDE.md` says.

use crate::schema::{Shape, Type};

/// Part 2 of the types.
pub const PART: [Type; 128] = [
    Type::new(
        "protocol.FoldingRangeWorkspaceClientCapabilities",
        Shape::Struct(&[309]),
    ),
    Type::pointer("*protocol.TextDocumentContentClientCapabilities", 258),
    Type::new(
        "protocol.TextDocumentContentClientCapabilities",
        Shape::Struct(&[157]),
    ),
    Type::new(
        "protocol.TextDocumentClientCapabilities",
        Shape::Struct(&[
            356, 177, 103, 193, 339, 123, 125, 398, 200, 308, 149, 151, 89, 95, 150, 98, 185, 299,
            268, 316, 179, 331, 294, 72, 333, 240, 253, 399, 207, 204, 132, 205,
        ]),
    ),
    Type::pointer("*protocol.TextDocumentSyncClientCapabilities", 261),
    Type::new(
        "protocol.TextDocumentSyncClientCapabilities",
        Shape::Struct(&[157, 420, 421, 142]),
    ),
    Type::pointer("*protocol.TextDocumentFilterClientCapabilities", 263),
    Type::new(
        "protocol.TextDocumentFilterClientCapabilities",
        Shape::Struct(&[314]),
    ),
    Type::new(
        "protocol.CompletionClientCapabilities",
        Shape::Struct(&[157, 104, 105, 215, 118, 106]),
    ),
    Type::new(
        "protocol.ClientCompletionItemOptions",
        Shape::Struct(&[344, 102, 155, 129, 289, 360, 210, 321, 216, 233]),
    ),
    Type::slice("[]protocol.MarkupKind", 40),
    Type::pointer("*protocol.CompletionItemTagOptions", 268),
    Type::new("protocol.CompletionItemTagOptions", Shape::Struct(&[409])),
    Type::pointer("*protocol.ClientCompletionItemResolveOptions", 270),
    Type::new(
        "protocol.ClientCompletionItemResolveOptions",
        Shape::Struct(&[293]),
    ),
    Type::pointer("*protocol.ClientCompletionItemInsertTextModeOptions", 272),
    Type::new(
        "protocol.ClientCompletionItemInsertTextModeOptions",
        Shape::Struct(&[411]),
    ),
    Type::slice("[]protocol.InsertTextMode", 105),
    Type::pointer("*protocol.ClientCompletionItemOptionsKind", 275),
    Type::new(
        "protocol.ClientCompletionItemOptionsKind",
        Shape::Struct(&[412]),
    ),
    Type::slice("[]protocol.CompletionItemKind", 97),
    Type::pointer("*protocol.CompletionListCapabilities", 278),
    Type::new(
        "protocol.CompletionListCapabilities",
        Shape::Struct(&[222, 67]),
    ),
    Type::pointer("*protocol.HoverClientCapabilities", 280),
    Type::new(
        "protocol.HoverClientCapabilities",
        Shape::Struct(&[157, 111]),
    ),
    Type::pointer("*protocol.SignatureHelpClientCapabilities", 282),
    Type::new(
        "protocol.SignatureHelpClientCapabilities",
        Shape::Struct(&[157, 340, 118]),
    ),
    Type::pointer("*protocol.ClientSignatureInformationOptions", 284),
    Type::new(
        "protocol.ClientSignatureInformationOptions",
        Shape::Struct(&[155, 279, 56, 260]),
    ),
    Type::pointer("*protocol.ClientSignatureParameterInformationOptions", 286),
    Type::new(
        "protocol.ClientSignatureParameterInformationOptions",
        Shape::Struct(&[234]),
    ),
    Type::pointer("*protocol.DeclarationClientCapabilities", 288),
    Type::new(
        "protocol.DeclarationClientCapabilities",
        Shape::Struct(&[157, 239]),
    ),
    Type::pointer("*protocol.DefinitionClientCapabilities", 290),
    Type::new(
        "protocol.DefinitionClientCapabilities",
        Shape::Struct(&[157, 239]),
    ),
    Type::pointer("*protocol.TypeDefinitionClientCapabilities", 292),
    Type::new(
        "protocol.TypeDefinitionClientCapabilities",
        Shape::Struct(&[157, 239]),
    ),
    Type::pointer("*protocol.ImplementationClientCapabilities", 294),
    Type::new(
        "protocol.ImplementationClientCapabilities",
        Shape::Struct(&[157, 239]),
    ),
    Type::pointer("*protocol.ReferenceClientCapabilities", 296),
    Type::new(
        "protocol.ReferenceClientCapabilities",
        Shape::Struct(&[157]),
    ),
    Type::pointer("*protocol.DocumentHighlightClientCapabilities", 298),
    Type::new(
        "protocol.DocumentHighlightClientCapabilities",
        Shape::Struct(&[157]),
    ),
    Type::new(
        "protocol.DocumentSymbolClientCapabilities",
        Shape::Struct(&[157, 355, 191, 359, 235]),
    ),
    Type::new(
        "protocol.CodeActionClientCapabilities",
        Shape::Struct(&[157, 91, 218, 144, 122, 322, 192, 156, 361]),
    ),
    Type::new(
        "protocol.ClientCodeActionLiteralOptions",
        Shape::Struct(&[90]),
    ),
    Type::new(
        "protocol.ClientCodeActionKindOptions",
        Shape::Struct(&[408]),
    ),
    Type::pointer("*protocol.ClientCodeActionResolveOptions", 304),
    Type::new(
        "protocol.ClientCodeActionResolveOptions",
        Shape::Struct(&[293]),
    ),
    Type::pointer("*protocol.CodeActionTagOptions", 306),
    Type::new("protocol.CodeActionTagOptions", Shape::Struct(&[407])),
    Type::pointer("*protocol.CodeLensClientCapabilities", 308),
    Type::new(
        "protocol.CodeLensClientCapabilities",
        Shape::Struct(&[157, 323]),
    ),
    Type::pointer("*protocol.ClientCodeLensResolveOptions", 310),
    Type::new(
        "protocol.ClientCodeLensResolveOptions",
        Shape::Struct(&[293]),
    ),
    Type::pointer("*protocol.DocumentLinkClientCapabilities", 312),
    Type::new(
        "protocol.DocumentLinkClientCapabilities",
        Shape::Struct(&[157, 387]),
    ),
    Type::pointer("*protocol.DocumentColorClientCapabilities", 314),
    Type::new(
        "protocol.DocumentColorClientCapabilities",
        Shape::Struct(&[157]),
    ),
    Type::pointer("*protocol.DocumentFormattingClientCapabilities", 316),
    Type::new(
        "protocol.DocumentFormattingClientCapabilities",
        Shape::Struct(&[157]),
    ),
    Type::pointer("*protocol.DocumentRangeFormattingClientCapabilities", 318),
    Type::new(
        "protocol.DocumentRangeFormattingClientCapabilities",
        Shape::Struct(&[157, 303]),
    ),
    Type::pointer("*protocol.DocumentOnTypeFormattingClientCapabilities", 320),
    Type::new(
        "protocol.DocumentOnTypeFormattingClientCapabilities",
        Shape::Struct(&[157]),
    ),
    Type::pointer("*protocol.RenameClientCapabilities", 322),
    Type::new(
        "protocol.RenameClientCapabilities",
        Shape::Struct(&[157, 286, 287, 192]),
    ),
    Type::pointer("*protocol.PrepareSupportDefaultBehavior", 324),
    Type::new("protocol.PrepareSupportDefaultBehavior", Shape::Uint32),
    Type::pointer("*protocol.FoldingRangeClientCapabilities", 326),
    Type::new(
        "protocol.FoldingRangeClientCapabilities",
        Shape::Struct(&[157, 301, 238, 181, 180]),
    ),
    Type::pointer("*protocol.ClientFoldingRangeKindOptions", 328),
    Type::new(
        "protocol.ClientFoldingRangeKindOptions",
        Shape::Struct(&[413]),
    ),
    Type::slice("[]protocol.FoldingRangeKind", 330),
    Type::new("protocol.FoldingRangeKind", Shape::Text),
    Type::pointer("*protocol.ClientFoldingRangeOptions", 332),
    Type::new("protocol.ClientFoldingRangeOptions", Shape::Struct(&[96])),
    Type::pointer("*protocol.SelectionRangeClientCapabilities", 334),
    Type::new(
        "protocol.SelectionRangeClientCapabilities",
        Shape::Struct(&[157]),
    ),
    Type::new(
        "protocol.PublishDiagnosticsClientCapabilities",
        Shape::Struct(&[416, 312, 362, 93, 122]),
    ),
    Type::pointer("*protocol.ClientDiagnosticsTagOptions", 337),
    Type::new(
        "protocol.ClientDiagnosticsTagOptions",
        Shape::Struct(&[406]),
    ),
    Type::pointer("*protocol.CallHierarchyClientCapabilities", 339),
    Type::new(
        "protocol.CallHierarchyClientCapabilities",
        Shape::Struct(&[157]),
    ),
    Type::new(
        "protocol.SemanticTokensClientCapabilities",
        Shape::Struct(&[157, 318, 383, 382, 184, 274, 254, 334, 70]),
    ),
    Type::new(
        "protocol.ClientSemanticTokensRequestOptions",
        Shape::Struct(&[298, 187]),
    ),
    Type::pointer("*protocol.Or_ClientSemanticTokensRequestOptions_range", 343),
    Type::new(
        "protocol.Or_ClientSemanticTokensRequestOptions_range",
        Shape::Union(&[344, 7]),
    ),
    Type::new(
        "protocol.Lit_ClientSemanticTokensRequestOptions_range_Item1",
        Shape::Struct(&[]),
    ),
    Type::pointer("*protocol.Or_ClientSemanticTokensRequestOptions_full", 346),
    Type::new(
        "protocol.Or_ClientSemanticTokensRequestOptions_full",
        Shape::Union(&[347, 7]),
    ),
    Type::new(
        "protocol.ClientSemanticTokensRequestFullDelta",
        Shape::Struct(&[127]),
    ),
    Type::slice("[]protocol.TokenFormat", 349),
    Type::new("protocol.TokenFormat", Shape::Text),
    Type::pointer("*protocol.LinkedEditingRangeClientCapabilities", 351),
    Type::new(
        "protocol.LinkedEditingRangeClientCapabilities",
        Shape::Struct(&[157]),
    ),
    Type::pointer("*protocol.MonikerClientCapabilities", 353),
    Type::new("protocol.MonikerClientCapabilities", Shape::Struct(&[157])),
    Type::pointer("*protocol.TypeHierarchyClientCapabilities", 355),
    Type::new(
        "protocol.TypeHierarchyClientCapabilities",
        Shape::Struct(&[157]),
    ),
    Type::pointer("*protocol.InlineValueClientCapabilities", 357),
    Type::new(
        "protocol.InlineValueClientCapabilities",
        Shape::Struct(&[157]),
    ),
    Type::pointer("*protocol.InlayHintClientCapabilities", 359),
    Type::new(
        "protocol.InlayHintClientCapabilities",
        Shape::Struct(&[157, 324]),
    ),
    Type::pointer("*protocol.ClientInlayHintResolveOptions", 361),
    Type::new(
        "protocol.ClientInlayHintResolveOptions",
        Shape::Struct(&[293]),
    ),
    Type::pointer("*protocol.DiagnosticClientCapabilities", 363),
    Type::new(
        "protocol.DiagnosticClientCapabilities",
        Shape::Struct(&[157, 311, 246, 312, 362, 93, 122]),
    ),
    Type::pointer("*protocol.InlineCompletionClientCapabilities", 365),
    Type::new(
        "protocol.InlineCompletionClientCapabilities",
        Shape::Struct(&[157]),
    ),
    Type::pointer("*protocol.NotebookDocumentClientCapabilities", 367),
    Type::new(
        "protocol.NotebookDocumentClientCapabilities",
        Shape::Struct(&[357]),
    ),
    Type::new(
        "protocol.NotebookDocumentSyncClientCapabilities",
        Shape::Struct(&[157, 167]),
    ),
    Type::new(
        "protocol.WindowClientCapabilities",
        Shape::Struct(&[423, 338, 337]),
    ),
    Type::pointer("*protocol.ShowMessageRequestClientCapabilities", 371),
    Type::new(
        "protocol.ShowMessageRequestClientCapabilities",
        Shape::Struct(&[249]),
    ),
    Type::pointer("*protocol.ClientShowMessageActionItemOptions", 373),
    Type::new(
        "protocol.ClientShowMessageActionItemOptions",
        Shape::Struct(&[60]),
    ),
    Type::pointer("*protocol.ShowDocumentClientCapabilities", 375),
    Type::new(
        "protocol.ShowDocumentClientCapabilities",
        Shape::Struct(&[353]),
    ),
    Type::pointer("*protocol.GeneralClientCapabilities", 377),
    Type::new(
        "protocol.GeneralClientCapabilities",
        Shape::Struct(&[347, 310, 245, 284]),
    ),
    Type::pointer("*protocol.StaleRequestSupportOptions", 379),
    Type::new(
        "protocol.StaleRequestSupportOptions",
        Shape::Struct(&[73, 326]),
    ),
    Type::pointer("*protocol.RegularExpressionsClientCapabilities", 381),
    Type::new(
        "protocol.RegularExpressionsClientCapabilities",
        Shape::Struct(&[161, 414]),
    ),
    Type::pointer("*protocol.MarkdownClientCapabilities", 383),
    Type::new(
        "protocol.MarkdownClientCapabilities",
        Shape::Struct(&[281, 414, 62]),
    ),
];
