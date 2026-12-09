//! Written by `tools/gofixtures` from gopls v0.24.0. Do not edit it:
//! change the tool and run it again, as `crates/lsptypes/CLAUDE.md` says.

use crate::schema::{Shape, Type};

/// Part 2 of the types.
pub const PART: [Type; 128] = [
    Type::new(
        "protocol.TextDocumentClientCapabilities",
        Shape::Struct(&[
            351, 174, 100, 190, 334, 120, 122, 393, 197, 303, 146, 148, 86, 92, 147, 95, 182, 294,
            264, 311, 176, 326, 289, 69, 328, 237, 249, 394, 204, 201, 129, 202,
        ]),
    ),
    Type::pointer("*protocol.TextDocumentSyncClientCapabilities", 258),
    Type::new(
        "protocol.TextDocumentSyncClientCapabilities",
        Shape::Struct(&[154, 415, 416, 139]),
    ),
    Type::pointer("*protocol.TextDocumentFilterClientCapabilities", 260),
    Type::new(
        "protocol.TextDocumentFilterClientCapabilities",
        Shape::Struct(&[309]),
    ),
    Type::new(
        "protocol.CompletionClientCapabilities",
        Shape::Struct(&[154, 101, 102, 212, 115, 103]),
    ),
    Type::new(
        "protocol.ClientCompletionItemOptions",
        Shape::Struct(&[339, 99, 152, 126, 284, 355, 207, 316, 213, 230]),
    ),
    Type::slice("[]protocol.MarkupKind", 35),
    Type::pointer("*protocol.CompletionItemTagOptions", 265),
    Type::new("protocol.CompletionItemTagOptions", Shape::Struct(&[404])),
    Type::pointer("*protocol.ClientCompletionItemResolveOptions", 267),
    Type::new(
        "protocol.ClientCompletionItemResolveOptions",
        Shape::Struct(&[288]),
    ),
    Type::pointer("*protocol.ClientCompletionItemInsertTextModeOptions", 269),
    Type::new(
        "protocol.ClientCompletionItemInsertTextModeOptions",
        Shape::Struct(&[406]),
    ),
    Type::slice("[]protocol.InsertTextMode", 102),
    Type::pointer("*protocol.ClientCompletionItemOptionsKind", 272),
    Type::new(
        "protocol.ClientCompletionItemOptionsKind",
        Shape::Struct(&[407]),
    ),
    Type::slice("[]protocol.CompletionItemKind", 94),
    Type::pointer("*protocol.CompletionListCapabilities", 275),
    Type::new(
        "protocol.CompletionListCapabilities",
        Shape::Struct(&[219, 64]),
    ),
    Type::pointer("*protocol.HoverClientCapabilities", 277),
    Type::new(
        "protocol.HoverClientCapabilities",
        Shape::Struct(&[154, 108]),
    ),
    Type::pointer("*protocol.SignatureHelpClientCapabilities", 279),
    Type::new(
        "protocol.SignatureHelpClientCapabilities",
        Shape::Struct(&[154, 335, 115]),
    ),
    Type::pointer("*protocol.ClientSignatureInformationOptions", 281),
    Type::new(
        "protocol.ClientSignatureInformationOptions",
        Shape::Struct(&[152, 274, 53, 256]),
    ),
    Type::pointer("*protocol.ClientSignatureParameterInformationOptions", 283),
    Type::new(
        "protocol.ClientSignatureParameterInformationOptions",
        Shape::Struct(&[231]),
    ),
    Type::pointer("*protocol.DeclarationClientCapabilities", 285),
    Type::new(
        "protocol.DeclarationClientCapabilities",
        Shape::Struct(&[154, 236]),
    ),
    Type::pointer("*protocol.DefinitionClientCapabilities", 287),
    Type::new(
        "protocol.DefinitionClientCapabilities",
        Shape::Struct(&[154, 236]),
    ),
    Type::pointer("*protocol.TypeDefinitionClientCapabilities", 289),
    Type::new(
        "protocol.TypeDefinitionClientCapabilities",
        Shape::Struct(&[154, 236]),
    ),
    Type::pointer("*protocol.ImplementationClientCapabilities", 291),
    Type::new(
        "protocol.ImplementationClientCapabilities",
        Shape::Struct(&[154, 236]),
    ),
    Type::pointer("*protocol.ReferenceClientCapabilities", 293),
    Type::new(
        "protocol.ReferenceClientCapabilities",
        Shape::Struct(&[154]),
    ),
    Type::pointer("*protocol.DocumentHighlightClientCapabilities", 295),
    Type::new(
        "protocol.DocumentHighlightClientCapabilities",
        Shape::Struct(&[154]),
    ),
    Type::new(
        "protocol.DocumentSymbolClientCapabilities",
        Shape::Struct(&[154, 350, 188, 354, 232]),
    ),
    Type::new(
        "protocol.CodeActionClientCapabilities",
        Shape::Struct(&[154, 88, 215, 141, 119, 317, 189, 153, 356]),
    ),
    Type::new(
        "protocol.ClientCodeActionLiteralOptions",
        Shape::Struct(&[87]),
    ),
    Type::new(
        "protocol.ClientCodeActionKindOptions",
        Shape::Struct(&[403]),
    ),
    Type::pointer("*protocol.ClientCodeActionResolveOptions", 301),
    Type::new(
        "protocol.ClientCodeActionResolveOptions",
        Shape::Struct(&[288]),
    ),
    Type::pointer("*protocol.CodeActionTagOptions", 303),
    Type::new("protocol.CodeActionTagOptions", Shape::Struct(&[402])),
    Type::pointer("*protocol.CodeLensClientCapabilities", 305),
    Type::new(
        "protocol.CodeLensClientCapabilities",
        Shape::Struct(&[154, 318]),
    ),
    Type::pointer("*protocol.ClientCodeLensResolveOptions", 307),
    Type::new(
        "protocol.ClientCodeLensResolveOptions",
        Shape::Struct(&[288]),
    ),
    Type::pointer("*protocol.DocumentLinkClientCapabilities", 309),
    Type::new(
        "protocol.DocumentLinkClientCapabilities",
        Shape::Struct(&[154, 382]),
    ),
    Type::pointer("*protocol.DocumentColorClientCapabilities", 311),
    Type::new(
        "protocol.DocumentColorClientCapabilities",
        Shape::Struct(&[154]),
    ),
    Type::pointer("*protocol.DocumentFormattingClientCapabilities", 313),
    Type::new(
        "protocol.DocumentFormattingClientCapabilities",
        Shape::Struct(&[154]),
    ),
    Type::pointer("*protocol.DocumentRangeFormattingClientCapabilities", 315),
    Type::new(
        "protocol.DocumentRangeFormattingClientCapabilities",
        Shape::Struct(&[154, 298]),
    ),
    Type::pointer("*protocol.DocumentOnTypeFormattingClientCapabilities", 317),
    Type::new(
        "protocol.DocumentOnTypeFormattingClientCapabilities",
        Shape::Struct(&[154]),
    ),
    Type::pointer("*protocol.RenameClientCapabilities", 319),
    Type::new(
        "protocol.RenameClientCapabilities",
        Shape::Struct(&[154, 281, 282, 189]),
    ),
    Type::pointer("*protocol.PrepareSupportDefaultBehavior", 321),
    Type::new("protocol.PrepareSupportDefaultBehavior", Shape::Uint32),
    Type::pointer("*protocol.FoldingRangeClientCapabilities", 323),
    Type::new(
        "protocol.FoldingRangeClientCapabilities",
        Shape::Struct(&[154, 296, 235, 178, 177]),
    ),
    Type::pointer("*protocol.ClientFoldingRangeKindOptions", 325),
    Type::new(
        "protocol.ClientFoldingRangeKindOptions",
        Shape::Struct(&[408]),
    ),
    Type::slice("[]protocol.FoldingRangeKind", 327),
    Type::new("protocol.FoldingRangeKind", Shape::Text),
    Type::pointer("*protocol.ClientFoldingRangeOptions", 329),
    Type::new("protocol.ClientFoldingRangeOptions", Shape::Struct(&[93])),
    Type::pointer("*protocol.SelectionRangeClientCapabilities", 331),
    Type::new(
        "protocol.SelectionRangeClientCapabilities",
        Shape::Struct(&[154]),
    ),
    Type::new(
        "protocol.PublishDiagnosticsClientCapabilities",
        Shape::Struct(&[411, 307, 357, 90, 119]),
    ),
    Type::pointer("*protocol.ClientDiagnosticsTagOptions", 334),
    Type::new(
        "protocol.ClientDiagnosticsTagOptions",
        Shape::Struct(&[401]),
    ),
    Type::pointer("*protocol.CallHierarchyClientCapabilities", 336),
    Type::new(
        "protocol.CallHierarchyClientCapabilities",
        Shape::Struct(&[154]),
    ),
    Type::new(
        "protocol.SemanticTokensClientCapabilities",
        Shape::Struct(&[154, 313, 378, 377, 181, 270, 250, 329, 67]),
    ),
    Type::new(
        "protocol.ClientSemanticTokensRequestOptions",
        Shape::Struct(&[293, 184]),
    ),
    Type::pointer("*protocol.Or_ClientSemanticTokensRequestOptions_range", 340),
    Type::new(
        "protocol.Or_ClientSemanticTokensRequestOptions_range",
        Shape::Union(&[341, 18]),
    ),
    Type::new(
        "protocol.Lit_ClientSemanticTokensRequestOptions_range_Item1",
        Shape::Struct(&[]),
    ),
    Type::pointer("*protocol.Or_ClientSemanticTokensRequestOptions_full", 343),
    Type::new(
        "protocol.Or_ClientSemanticTokensRequestOptions_full",
        Shape::Union(&[344, 18]),
    ),
    Type::new(
        "protocol.ClientSemanticTokensRequestFullDelta",
        Shape::Struct(&[124]),
    ),
    Type::slice("[]protocol.TokenFormat", 346),
    Type::new("protocol.TokenFormat", Shape::Text),
    Type::pointer("*protocol.LinkedEditingRangeClientCapabilities", 348),
    Type::new(
        "protocol.LinkedEditingRangeClientCapabilities",
        Shape::Struct(&[154]),
    ),
    Type::pointer("*protocol.MonikerClientCapabilities", 350),
    Type::new("protocol.MonikerClientCapabilities", Shape::Struct(&[154])),
    Type::pointer("*protocol.TypeHierarchyClientCapabilities", 352),
    Type::new(
        "protocol.TypeHierarchyClientCapabilities",
        Shape::Struct(&[154]),
    ),
    Type::pointer("*protocol.InlineValueClientCapabilities", 354),
    Type::new(
        "protocol.InlineValueClientCapabilities",
        Shape::Struct(&[154]),
    ),
    Type::pointer("*protocol.InlayHintClientCapabilities", 356),
    Type::new(
        "protocol.InlayHintClientCapabilities",
        Shape::Struct(&[154, 319]),
    ),
    Type::pointer("*protocol.ClientInlayHintResolveOptions", 358),
    Type::new(
        "protocol.ClientInlayHintResolveOptions",
        Shape::Struct(&[288]),
    ),
    Type::pointer("*protocol.DiagnosticClientCapabilities", 360),
    Type::new(
        "protocol.DiagnosticClientCapabilities",
        Shape::Struct(&[154, 306, 243, 307, 357, 90, 119]),
    ),
    Type::pointer("*protocol.InlineCompletionClientCapabilities", 362),
    Type::new(
        "protocol.InlineCompletionClientCapabilities",
        Shape::Struct(&[154]),
    ),
    Type::pointer("*protocol.NotebookDocumentClientCapabilities", 364),
    Type::new(
        "protocol.NotebookDocumentClientCapabilities",
        Shape::Struct(&[352]),
    ),
    Type::new(
        "protocol.NotebookDocumentSyncClientCapabilities",
        Shape::Struct(&[154, 164]),
    ),
    Type::new(
        "protocol.WindowClientCapabilities",
        Shape::Struct(&[418, 333, 332]),
    ),
    Type::pointer("*protocol.ShowMessageRequestClientCapabilities", 368),
    Type::new(
        "protocol.ShowMessageRequestClientCapabilities",
        Shape::Struct(&[246]),
    ),
    Type::pointer("*protocol.ClientShowMessageActionItemOptions", 370),
    Type::new(
        "protocol.ClientShowMessageActionItemOptions",
        Shape::Struct(&[57]),
    ),
    Type::pointer("*protocol.ShowDocumentClientCapabilities", 372),
    Type::new(
        "protocol.ShowDocumentClientCapabilities",
        Shape::Struct(&[348]),
    ),
    Type::pointer("*protocol.GeneralClientCapabilities", 374),
    Type::new(
        "protocol.GeneralClientCapabilities",
        Shape::Struct(&[342, 305, 242, 279]),
    ),
    Type::pointer("*protocol.StaleRequestSupportOptions", 376),
    Type::new(
        "protocol.StaleRequestSupportOptions",
        Shape::Struct(&[70, 321]),
    ),
    Type::pointer("*protocol.RegularExpressionsClientCapabilities", 378),
    Type::new(
        "protocol.RegularExpressionsClientCapabilities",
        Shape::Struct(&[158, 409]),
    ),
    Type::pointer("*protocol.MarkdownClientCapabilities", 380),
    Type::new(
        "protocol.MarkdownClientCapabilities",
        Shape::Struct(&[276, 409, 59]),
    ),
    Type::slice("[]protocol.PositionEncodingKind", 382),
    Type::new("protocol.PositionEncodingKind", Shape::Text),
    Type::pointer("*protocol.TraceValue", 384),
];
