//! Written by `tools/gofixtures` from gopls v0.24.0. Do not edit it:
//! change the tool and run it again, as `crates/lsptypes/CLAUDE.md` says.

use crate::schema::{Shape, Type};

/// Part 3 of the types.
pub const PART: [Type; 23] = [
    Type::new("protocol.SignatureHelp", Shape::Struct(&[285, 6, 4])),
    Type::slice("[]protocol.SignatureInformation", 386),
    Type::new(
        "protocol.SignatureInformation",
        Shape::Struct(&[176, 102, 224, 4]),
    ),
    Type::pointer("*protocol.Or_SignatureInformation_documentation", 388),
    Type::new(
        "protocol.Or_SignatureInformation_documentation",
        Shape::Union(&[24, 2]),
    ),
    Type::slice("[]protocol.ParameterInformation", 390),
    Type::new("protocol.ParameterInformation", Shape::Struct(&[176, 100])),
    Type::new("protocol.TextDocumentContentParams", Shape::Struct(&[345])),
    Type::new(
        "protocol.TypeDefinitionParams",
        Shape::Struct(&[315, 227, 240, 368, 226]),
    ),
    Type::new(
        "protocol.TypeHierarchyPrepareParams",
        Shape::Struct(&[315, 227, 240, 368]),
    ),
    Type::new(
        "protocol.TypeHierarchySubtypesParams",
        Shape::Struct(&[167, 368, 226]),
    ),
    Type::new(
        "protocol.TypeHierarchyItem",
        Shape::Struct(&[200, 170, 307, 79, 345, 240, 274, 67]),
    ),
    Type::new(
        "protocol.TypeHierarchySupertypesParams",
        Shape::Struct(&[167, 368, 226]),
    ),
    Type::new(
        "protocol.WillSaveTextDocumentParams",
        Shape::Struct(&[315, 249]),
    ),
    Type::new("protocol.TextDocumentSaveReason", Shape::Uint32),
    Type::new(
        "protocol.WorkDoneProgressCancelParams",
        Shape::Struct(&[325]),
    ),
    Type::new(
        "protocol.WorkspaceDiagnosticParams",
        Shape::Struct(&[143, 235, 368, 226]),
    ),
    Type::slice("[]protocol.PreviousResultID", 402),
    Type::new("protocol.PreviousResultID", Shape::Struct(&[345, 346])),
    Type::new(
        "protocol.WorkspaceSymbol",
        Shape::Struct(&[190, 67, 200, 170, 307, 57]),
    ),
    Type::new(
        "protocol.OrPLocation_workspace_symbol",
        Shape::Union(&[30, 405]),
    ),
    Type::new("protocol.LocationUriOnly", Shape::Struct(&[345])),
    Type::new(
        "protocol.WorkspaceSymbolParams",
        Shape::Struct(&[239, 368, 226]),
    ),
];
