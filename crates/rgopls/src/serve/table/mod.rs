//! What gopls v0.24.0 is, as tables written from gopls itself: the
//! methods its server dispatches, and the build it reports.

mod methods;
mod modules;

use lsptypes::TypeId;

pub use methods::METHODS;
pub use modules::{DEPS, GO_VERSION, MAIN};

/// One method that gopls's `serverDispatch` knows.
#[derive(Clone, Copy, Debug)]
pub struct Method {
    /// The name on the wire, such as `textDocument/hover`.
    pub name: &'static str,
    /// The function of gopls's server that handles it, which gopls names
    /// in the error for a method it does not have.
    pub function: &'static str,
    /// The Go type the parameters decode into, or nothing for a method
    /// without parameters.
    pub params: &'static str,
    /// Whether gopls has the method. It answers the others with an
    /// error, after decoding their parameters.
    pub implemented: bool,
}

impl Method {
    /// The type the parameters decode into, or nothing for a method
    /// without parameters.
    #[must_use]
    pub fn kind(&self) -> Option<TypeId> {
        TypeId::named(self.params.strip_prefix("protocol.")?)
    }
}

/// One Go module of a build.
#[derive(Clone, Copy, Debug)]
pub struct Module {
    /// The module path.
    pub path: &'static str,
    /// The version.
    pub version: &'static str,
    /// The checksum of `go.sum`.
    pub sum: &'static str,
}

/// The method called `name`, if gopls dispatches one.
#[must_use]
pub fn method(name: &str) -> Option<&'static Method> {
    let at = METHODS.binary_search_by(|method| method.name.cmp(name));
    METHODS.get(at.ok()?)
}

#[cfg(test)]
mod tests {
    use super::{METHODS, Method, method};

    #[test]
    fn every_method_is_found_by_its_name() {
        assert!(METHODS.is_sorted_by(|a, b| a.name < b.name));
        assert_eq!(METHODS.len(), 76);
        for known in METHODS {
            assert_eq!(
                method(known.name).map(|found| found.function),
                Some(known.function)
            );
        }
        assert!(method("textDocument/nosuch").is_none());
        assert!(method("").is_none());
    }

    #[test]
    fn the_parameters_of_every_method_have_a_type() {
        let bare: Vec<&str> = METHODS
            .iter()
            .filter(|known| known.kind().is_none())
            .map(|known| known.name)
            .collect();
        assert_eq!(bare, ["exit", "shutdown"]);
        let hover = method("textDocument/hover").and_then(Method::kind);
        assert_eq!(hover, lsptypes::TypeId::named("HoverParams"));
        assert!(
            METHODS
                .iter()
                .all(|known| known.kind().is_some() != known.params.is_empty())
        );
    }
}
