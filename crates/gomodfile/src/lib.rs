//! `go.mod` and `go.work` files as Go reads and prints them: a port of the
//! syntax half of `golang.org/x/mod/modfile`.
//!
//! [`parse()`] turns the bytes of a file into a [`FileSyntax`]: statements,
//! their tokens, and every comment with the node it belongs to.
//! [`format()`] prints a tree in standard style. Both follow Go to the byte,
//! positions and error messages included, because gopls shows those to the
//! user and its tests expect them.
//!
//! ```
//! let file = gomodfile::parse("go.mod", b"module  m // why\n").unwrap();
//! assert_eq!(gomodfile::format(&file), b"module m // why\n");
//! ```

mod fault;
mod lex;
mod parse;
mod print;
mod tree;

#[cfg(test)]
mod tests;

pub use fault::ParseError;
pub use parse::parse;
pub use print::format;
pub use tree::{
    Comment, CommentBlock, Comments, FileSyntax, Line, LineBlock, Paren, Pos, Position, Run, Stmt,
    Text,
};
