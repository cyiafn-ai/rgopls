//! Written by `tools/gofixtures` from gopls v0.24.0. Do not edit it:
//! change the tool and run it again, as `crates/lsptypes/CLAUDE.md` says.

use crate::schema::{Shape, Type};

/// Part 3 of the types.
pub const PART: [Type; 43] = [
    Type::new("protocol.TraceValue", Shape::Text),
    Type::new(
        "protocol.PrepareRenameParams",
        Shape::Struct(&[366, 278, 291, 419]),
    ),
    Type::new("protocol.ProgressParams", Shape::Struct(&[376, 398])),
    Type::new(
        "protocol.ReferenceParams",
        Shape::Struct(&[113, 366, 278, 291, 419, 277]),
    ),
    Type::new("protocol.ReferenceContext", Shape::Struct(&[198])),
    Type::new("protocol.RenameFilesParams", Shape::Struct(&[172])),
    Type::slice("[]protocol.FileRename", 391),
    Type::new("protocol.FileRename", Shape::Struct(&[263, 255])),
    Type::new(
        "protocol.RenameParams",
        Shape::Struct(&[253, 366, 278, 291, 419]),
    ),
    Type::new(
        "protocol.SelectionRangeParams",
        Shape::Struct(&[366, 280, 419, 277]),
    ),
    Type::slice("[]protocol.Position", 8),
    Type::new(
        "protocol.SemanticTokensDeltaParams",
        Shape::Struct(&[366, 285, 419, 277]),
    ),
    Type::new(
        "protocol.SemanticTokensParams",
        Shape::Struct(&[366, 419, 277]),
    ),
    Type::new(
        "protocol.SemanticTokensRangeParams",
        Shape::Struct(&[366, 291, 419, 277]),
    ),
    Type::new("protocol.SetTraceParams", Shape::Struct(&[399])),
    Type::new(
        "protocol.SignatureHelpParams",
        Shape::Struct(&[114, 366, 278, 291, 419]),
    ),
    Type::pointer("*protocol.SignatureHelpContext", 401),
    Type::new(
        "protocol.SignatureHelpContext",
        Shape::Struct(&[388, 384, 216, 55]),
    ),
    Type::new("protocol.SignatureHelpTriggerKind", Shape::Uint32),
    Type::pointer("*protocol.SignatureHelp", 404),
    Type::new("protocol.SignatureHelp", Shape::Struct(&[336, 54, 52])),
    Type::slice("[]protocol.SignatureInformation", 406),
    Type::new(
        "protocol.SignatureInformation",
        Shape::Struct(&[227, 151, 275, 52]),
    ),
    Type::pointer("*protocol.Or_SignatureInformation_documentation", 408),
    Type::new(
        "protocol.Or_SignatureInformation_documentation",
        Shape::Union(&[34, 2]),
    ),
    Type::slice("[]protocol.ParameterInformation", 410),
    Type::new("protocol.ParameterInformation", Shape::Struct(&[227, 149])),
    Type::new("protocol.TextDocumentContentParams", Shape::Struct(&[396])),
    Type::new(
        "protocol.TypeDefinitionParams",
        Shape::Struct(&[366, 278, 291, 419, 277]),
    ),
    Type::new(
        "protocol.TypeHierarchyPrepareParams",
        Shape::Struct(&[366, 278, 291, 419]),
    ),
    Type::new(
        "protocol.TypeHierarchySubtypesParams",
        Shape::Struct(&[218, 419, 277]),
    ),
    Type::new(
        "protocol.TypeHierarchyItem",
        Shape::Struct(&[251, 221, 358, 128, 396, 291, 325, 116]),
    ),
    Type::new(
        "protocol.TypeHierarchySupertypesParams",
        Shape::Struct(&[218, 419, 277]),
    ),
    Type::new(
        "protocol.WillSaveTextDocumentParams",
        Shape::Struct(&[366, 300]),
    ),
    Type::new("protocol.TextDocumentSaveReason", Shape::Uint32),
    Type::new(
        "protocol.WorkDoneProgressCancelParams",
        Shape::Struct(&[376]),
    ),
    Type::new(
        "protocol.WorkspaceDiagnosticParams",
        Shape::Struct(&[194, 286, 419, 277]),
    ),
    Type::slice("[]protocol.PreviousResultID", 422),
    Type::new("protocol.PreviousResultID", Shape::Struct(&[396, 397])),
    Type::new(
        "protocol.WorkspaceSymbol",
        Shape::Struct(&[241, 116, 251, 221, 358, 106]),
    ),
    Type::new(
        "protocol.OrPLocation_workspace_symbol",
        Shape::Union(&[40, 425]),
    ),
    Type::new("protocol.LocationUriOnly", Shape::Struct(&[396])),
    Type::new(
        "protocol.WorkspaceSymbolParams",
        Shape::Struct(&[290, 419, 277]),
    ),
];
