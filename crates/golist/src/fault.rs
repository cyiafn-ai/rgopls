//! What is wrong with a package before its imports are followed.

use gobuild::{Fault, Position};
use gosyntax::literal::quote;

/// What is wrong with the directory of a package.
pub enum DataFault {
    /// No Go files for the build: it holds the directory.
    NoGo(Box<str>),
    /// A Go file does not parse: the place and the message of the first
    /// error.
    Syntax(Position, Box<str>),
    /// Any other error, in Go's words.
    Other(Box<str>),
}

impl From<Fault> for DataFault {
    fn from(fault: Fault) -> Self {
        match fault {
            Fault::NoGo(dir) => Self::NoGo(dir),
            Fault::Syntax(errors) => match errors.into_iter().next() {
                Some(first) => Self::Syntax(first.at, first.message),
                None => Self::Other(Box::default()),
            },
            other @ (Fault::MultiplePackages(_) | Fault::Other(_)) => {
                Self::Other(other.to_string().into())
            }
        }
    }
}

/// Go's refusal of an import path that no directory is looked up for.
pub fn refused_path(path: &str) -> Option<DataFault> {
    let text = if path.starts_with("mod/") {
        format!("disallowed import path {}", quote(path))
    } else if path.contains('@') {
        "can only use path@version syntax with 'go get' and 'go install' in module-aware mode"
            .into()
    } else {
        return None;
    };
    Some(DataFault::Other(text.into()))
}
