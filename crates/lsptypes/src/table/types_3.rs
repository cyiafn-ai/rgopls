//! Written by `tools/gofixtures` from gopls v0.24.0. Do not edit it:
//! change the tool and run it again, as `crates/lsptypes/CLAUDE.md` says.

use crate::schema::{Shape, Type};

/// Part 3 of the types.
pub const PART: [Type; 44] = [
    Type::pointer("*protocol.TraceValue", 385),
    Type::new("protocol.TraceValue", Shape::Text),
    Type::new(
        "protocol.PrepareRenameParams",
        Shape::Struct(&[369, 281, 294, 422]),
    ),
    Type::new("protocol.ProgressParams", Shape::Struct(&[379, 401])),
    Type::new(
        "protocol.ReferenceParams",
        Shape::Struct(&[116, 369, 281, 294, 422, 280]),
    ),
    Type::new("protocol.ReferenceContext", Shape::Struct(&[201])),
    Type::new("protocol.RenameFilesParams", Shape::Struct(&[175])),
    Type::slice("[]protocol.FileRename", 392),
    Type::new("protocol.FileRename", Shape::Struct(&[266, 258])),
    Type::new(
        "protocol.RenameParams",
        Shape::Struct(&[256, 369, 281, 294, 422]),
    ),
    Type::new(
        "protocol.SelectionRangeParams",
        Shape::Struct(&[369, 283, 422, 280]),
    ),
    Type::slice("[]protocol.Position", 5),
    Type::new(
        "protocol.SemanticTokensDeltaParams",
        Shape::Struct(&[369, 288, 422, 280]),
    ),
    Type::new(
        "protocol.SemanticTokensParams",
        Shape::Struct(&[369, 422, 280]),
    ),
    Type::new(
        "protocol.SemanticTokensRangeParams",
        Shape::Struct(&[369, 294, 422, 280]),
    ),
    Type::new("protocol.SetTraceParams", Shape::Struct(&[402])),
    Type::new(
        "protocol.SignatureHelpParams",
        Shape::Struct(&[117, 369, 281, 294, 422]),
    ),
    Type::pointer("*protocol.SignatureHelpContext", 402),
    Type::new(
        "protocol.SignatureHelpContext",
        Shape::Struct(&[391, 387, 219, 58]),
    ),
    Type::new("protocol.SignatureHelpTriggerKind", Shape::Uint32),
    Type::pointer("*protocol.SignatureHelp", 405),
    Type::new("protocol.SignatureHelp", Shape::Struct(&[339, 57, 55])),
    Type::slice("[]protocol.SignatureInformation", 407),
    Type::new(
        "protocol.SignatureInformation",
        Shape::Struct(&[230, 154, 278, 55]),
    ),
    Type::pointer("*protocol.Or_SignatureInformation_documentation", 409),
    Type::new(
        "protocol.Or_SignatureInformation_documentation",
        Shape::Union(&[36, 1]),
    ),
    Type::slice("[]protocol.ParameterInformation", 411),
    Type::new("protocol.ParameterInformation", Shape::Struct(&[230, 152])),
    Type::new("protocol.TextDocumentContentParams", Shape::Struct(&[399])),
    Type::new(
        "protocol.TypeDefinitionParams",
        Shape::Struct(&[369, 281, 294, 422, 280]),
    ),
    Type::new(
        "protocol.TypeHierarchyPrepareParams",
        Shape::Struct(&[369, 281, 294, 422]),
    ),
    Type::new(
        "protocol.TypeHierarchySubtypesParams",
        Shape::Struct(&[221, 422, 280]),
    ),
    Type::new(
        "protocol.TypeHierarchyItem",
        Shape::Struct(&[254, 224, 361, 131, 399, 294, 328, 119]),
    ),
    Type::new(
        "protocol.TypeHierarchySupertypesParams",
        Shape::Struct(&[221, 422, 280]),
    ),
    Type::new(
        "protocol.WillSaveTextDocumentParams",
        Shape::Struct(&[369, 303]),
    ),
    Type::new("protocol.TextDocumentSaveReason", Shape::Uint32),
    Type::new(
        "protocol.WorkDoneProgressCancelParams",
        Shape::Struct(&[379]),
    ),
    Type::new(
        "protocol.WorkspaceDiagnosticParams",
        Shape::Struct(&[197, 289, 422, 280]),
    ),
    Type::slice("[]protocol.PreviousResultID", 423),
    Type::new("protocol.PreviousResultID", Shape::Struct(&[399, 400])),
    Type::new(
        "protocol.WorkspaceSymbol",
        Shape::Struct(&[244, 119, 254, 224, 361, 109]),
    ),
    Type::new(
        "protocol.OrPLocation_workspace_symbol",
        Shape::Union(&[2, 426]),
    ),
    Type::new("protocol.LocationUriOnly", Shape::Struct(&[399])),
    Type::new(
        "protocol.WorkspaceSymbolParams",
        Shape::Struct(&[293, 422, 280]),
    ),
];
