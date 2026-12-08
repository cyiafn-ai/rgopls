//! Written by `tools/gofixtures` from gopls v0.24.0. Do not edit it:
//! change the tool and run it again, as `crates/lsptypes/CLAUDE.md` says.

use crate::schema::{Shape, Type};

/// Part 3 of the types.
pub const PART: [Type; 31] = [
    Type::new(
        "protocol.SemanticTokensParams",
        Shape::Struct(&[318, 371, 229]),
    ),
    Type::new(
        "protocol.SemanticTokensRangeParams",
        Shape::Struct(&[318, 243, 371, 229]),
    ),
    Type::new("protocol.SetTraceParams", Shape::Struct(&[351])),
    Type::new(
        "protocol.SignatureHelpParams",
        Shape::Struct(&[66, 318, 230, 243, 371]),
    ),
    Type::pointer("*protocol.SignatureHelpContext", 389),
    Type::new(
        "protocol.SignatureHelpContext",
        Shape::Struct(&[340, 336, 168, 7]),
    ),
    Type::new("protocol.SignatureHelpTriggerKind", Shape::Uint32),
    Type::pointer("*protocol.SignatureHelp", 392),
    Type::new("protocol.SignatureHelp", Shape::Struct(&[288, 6, 4])),
    Type::slice("[]protocol.SignatureInformation", 394),
    Type::new(
        "protocol.SignatureInformation",
        Shape::Struct(&[179, 103, 227, 4]),
    ),
    Type::pointer("*protocol.Or_SignatureInformation_documentation", 396),
    Type::new(
        "protocol.Or_SignatureInformation_documentation",
        Shape::Union(&[34, 2]),
    ),
    Type::slice("[]protocol.ParameterInformation", 398),
    Type::new("protocol.ParameterInformation", Shape::Struct(&[179, 101])),
    Type::new("protocol.TextDocumentContentParams", Shape::Struct(&[348])),
    Type::new(
        "protocol.TypeDefinitionParams",
        Shape::Struct(&[318, 230, 243, 371, 229]),
    ),
    Type::new(
        "protocol.TypeHierarchyPrepareParams",
        Shape::Struct(&[318, 230, 243, 371]),
    ),
    Type::new(
        "protocol.TypeHierarchySubtypesParams",
        Shape::Struct(&[170, 371, 229]),
    ),
    Type::new(
        "protocol.TypeHierarchyItem",
        Shape::Struct(&[203, 173, 310, 80, 348, 243, 277, 68]),
    ),
    Type::new(
        "protocol.TypeHierarchySupertypesParams",
        Shape::Struct(&[170, 371, 229]),
    ),
    Type::new(
        "protocol.WillSaveTextDocumentParams",
        Shape::Struct(&[318, 252]),
    ),
    Type::new("protocol.TextDocumentSaveReason", Shape::Uint32),
    Type::new(
        "protocol.WorkDoneProgressCancelParams",
        Shape::Struct(&[328]),
    ),
    Type::new(
        "protocol.WorkspaceDiagnosticParams",
        Shape::Struct(&[146, 238, 371, 229]),
    ),
    Type::slice("[]protocol.PreviousResultID", 410),
    Type::new("protocol.PreviousResultID", Shape::Struct(&[348, 349])),
    Type::new(
        "protocol.WorkspaceSymbol",
        Shape::Struct(&[193, 68, 203, 173, 310, 58]),
    ),
    Type::new(
        "protocol.OrPLocation_workspace_symbol",
        Shape::Union(&[40, 413]),
    ),
    Type::new("protocol.LocationUriOnly", Shape::Struct(&[348])),
    Type::new(
        "protocol.WorkspaceSymbolParams",
        Shape::Struct(&[242, 371, 229]),
    ),
];
