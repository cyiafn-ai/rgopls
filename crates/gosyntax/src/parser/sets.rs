//! The sets of tokens at which the parser resumes after a mistake.

use crate::token::Token;

/// Whether a statement can start with `tok`: where to resume after a bad
/// statement.
pub const fn stmt_start(tok: Token) -> bool {
    use Token as T;
    matches!(
        tok,
        T::Break
            | T::Const
            | T::Continue
            | T::Defer
            | T::Fallthrough
            | T::For
            | T::Go
            | T::Goto
            | T::If
            | T::Return
            | T::Select
            | T::Switch
            | T::Type
            | T::Var
    )
}

/// Whether a declaration can start with `tok`.
pub const fn decl_start(tok: Token) -> bool {
    matches!(tok, Token::Import | Token::Const | Token::Type | Token::Var)
}

/// Whether `tok` can follow an expression.
pub const fn expr_end(tok: Token) -> bool {
    use Token as T;
    matches!(
        tok,
        T::Comma | T::Colon | T::Semicolon | T::Rparen | T::Rbrack | T::Rbrace
    )
}
