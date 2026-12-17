//! Written by `tools/gofixtures` from gopls v0.24.0. Do not edit it:
//! change the tool and run it again, as `crates/lsptypes/CLAUDE.md` says.

use crate::schema::{Shape, Type};

/// Part 3 of the types.
pub const PART: [Type; 46] = [
    Type::slice("[]protocol.PositionEncodingKind", 385),
    Type::new("protocol.PositionEncodingKind", Shape::Text),
    Type::pointer("*protocol.TraceValue", 387),
    Type::new("protocol.TraceValue", Shape::Text),
    Type::new(
        "protocol.PrepareRenameParams",
        Shape::Struct(&[371, 283, 296, 424]),
    ),
    Type::new("protocol.ProgressParams", Shape::Struct(&[381, 403])),
    Type::new(
        "protocol.ReferenceParams",
        Shape::Struct(&[116, 371, 283, 296, 424, 282]),
    ),
    Type::new("protocol.ReferenceContext", Shape::Struct(&[201])),
    Type::new("protocol.RenameFilesParams", Shape::Struct(&[175])),
    Type::slice("[]protocol.FileRename", 394),
    Type::new("protocol.FileRename", Shape::Struct(&[267, 259])),
    Type::new(
        "protocol.RenameParams",
        Shape::Struct(&[257, 371, 283, 296, 424]),
    ),
    Type::new(
        "protocol.SelectionRangeParams",
        Shape::Struct(&[371, 285, 424, 282]),
    ),
    Type::slice("[]protocol.Position", 5),
    Type::new(
        "protocol.SemanticTokensDeltaParams",
        Shape::Struct(&[371, 290, 424, 282]),
    ),
    Type::new(
        "protocol.SemanticTokensParams",
        Shape::Struct(&[371, 424, 282]),
    ),
    Type::new(
        "protocol.SemanticTokensRangeParams",
        Shape::Struct(&[371, 296, 424, 282]),
    ),
    Type::new("protocol.SetTraceParams", Shape::Struct(&[404])),
    Type::new(
        "protocol.SignatureHelpParams",
        Shape::Struct(&[117, 371, 283, 296, 424]),
    ),
    Type::pointer("*protocol.SignatureHelpContext", 404),
    Type::new(
        "protocol.SignatureHelpContext",
        Shape::Struct(&[393, 389, 219, 58]),
    ),
    Type::new("protocol.SignatureHelpTriggerKind", Shape::Uint32),
    Type::pointer("*protocol.SignatureHelp", 407),
    Type::new("protocol.SignatureHelp", Shape::Struct(&[341, 57, 55])),
    Type::slice("[]protocol.SignatureInformation", 409),
    Type::new(
        "protocol.SignatureInformation",
        Shape::Struct(&[230, 154, 280, 55]),
    ),
    Type::pointer("*protocol.Or_SignatureInformation_documentation", 411),
    Type::new(
        "protocol.Or_SignatureInformation_documentation",
        Shape::Union(&[39, 1]),
    ),
    Type::slice("[]protocol.ParameterInformation", 413),
    Type::new("protocol.ParameterInformation", Shape::Struct(&[230, 152])),
    Type::new("protocol.TextDocumentContentParams", Shape::Struct(&[401])),
    Type::new(
        "protocol.TypeDefinitionParams",
        Shape::Struct(&[371, 283, 296, 424, 282]),
    ),
    Type::new(
        "protocol.TypeHierarchyPrepareParams",
        Shape::Struct(&[371, 283, 296, 424]),
    ),
    Type::new(
        "protocol.TypeHierarchySubtypesParams",
        Shape::Struct(&[221, 424, 282]),
    ),
    Type::new(
        "protocol.TypeHierarchyItem",
        Shape::Struct(&[255, 224, 363, 131, 401, 296, 330, 119]),
    ),
    Type::new(
        "protocol.TypeHierarchySupertypesParams",
        Shape::Struct(&[221, 424, 282]),
    ),
    Type::new(
        "protocol.WillSaveTextDocumentParams",
        Shape::Struct(&[371, 305]),
    ),
    Type::new("protocol.TextDocumentSaveReason", Shape::Uint32),
    Type::new(
        "protocol.WorkDoneProgressCancelParams",
        Shape::Struct(&[381]),
    ),
    Type::new(
        "protocol.WorkspaceDiagnosticParams",
        Shape::Struct(&[197, 291, 424, 282]),
    ),
    Type::slice("[]protocol.PreviousResultID", 425),
    Type::new("protocol.PreviousResultID", Shape::Struct(&[401, 402])),
    Type::new(
        "protocol.WorkspaceSymbol",
        Shape::Struct(&[244, 119, 255, 224, 363, 109]),
    ),
    Type::new(
        "protocol.OrPLocation_workspace_symbol",
        Shape::Union(&[2, 428]),
    ),
    Type::new("protocol.LocationUriOnly", Shape::Struct(&[401])),
    Type::new(
        "protocol.WorkspaceSymbolParams",
        Shape::Struct(&[295, 424, 282]),
    ),
];
