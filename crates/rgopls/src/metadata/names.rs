//! The names a package goes by, each a type of its own so that one
//! cannot stand where another is meant. The text of a name is shared:
//! a copy of a name costs no memory.

use std::borrow::Borrow;
use std::sync::Arc;

/// A type for one kind of name: a shared text.
macro_rules! name {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(Arc<str>);

        impl $name {
            /// The name with the shared text `text`.
            #[must_use]
            pub fn of(text: &Arc<str>) -> Self {
                Self(Arc::clone(text))
            }

            /// The name as text.
            #[must_use]
            pub fn as_str(&self) -> &str {
                &self.0
            }

            /// The shared text of the name.
            #[must_use]
            pub const fn text(&self) -> &Arc<str> {
                &self.0
            }
        }

        impl From<&str> for $name {
            fn from(text: &str) -> Self {
                Self(Arc::from(text))
            }
        }

        impl Borrow<str> for $name {
            fn borrow(&self) -> &str {
                &self.0
            }
        }
    };
}

name! {
    /// What the `go` command calls a package, such as `a [a.test]`:
    /// gopls's `PackageID`. The package of files named on a command
    /// line has the path of its file behind the ID.
    Id
}

name! {
    /// The path that the symbols of a package are known by, such as
    /// `vendor/example.com/a`: gopls's `PackagePath`.
    PkgPath
}

name! {
    /// The path in an import declaration, such as `example.com/a`:
    /// gopls's `ImportPath`.
    ImportPath
}

name! {
    /// The URI of a file.
    Uri
}
