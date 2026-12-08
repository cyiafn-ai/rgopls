//! The lists a package keeps its files and declarations on, and which
//! list a file name is for.

/// A list of file names of a package, as `go list` has them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum List {
    /// `GoFiles`: the Go files of the package, without cgo and tests.
    Go,
    /// `CgoFiles`: the Go files that import `C`.
    Cgo,
    /// `IgnoredGoFiles`: the Go files that are not for this build.
    IgnoredGo,
    /// `IgnoredOtherFiles`: the other sources that are not for this build.
    IgnoredOther,
    /// `CFiles`: `.c`.
    C,
    /// `CXXFiles`: `.cc`, `.cpp` and `.cxx`.
    Cxx,
    /// `MFiles`: `.m`.
    M,
    /// `HFiles`: `.h`, `.hh`, `.hpp` and `.hxx`.
    H,
    /// `FFiles`: `.f`, `.F`, `.for` and `.f90`.
    F,
    /// `SFiles`: `.s`, and with cgo also `.S` and `.sx`.
    S,
    /// `SwigFiles`: `.swig`.
    Swig,
    /// `SwigCXXFiles`: `.swigcxx`.
    SwigCxx,
    /// `SysoFiles`: `.syso`.
    Syso,
    /// `TestGoFiles`: the `_test.go` files of the package itself.
    TestGo,
    /// `XTestGoFiles`: the `_test.go` files of the package `x_test`.
    XTestGo,
    /// `InvalidGoFiles`: the Go files with a problem, which may be on
    /// another list too.
    InvalidGo,
}

impl List {
    /// Every list, in the order `go list` prints them.
    pub const ALL: [Self; 16] = [
        Self::Go,
        Self::Cgo,
        Self::IgnoredGo,
        Self::InvalidGo,
        Self::IgnoredOther,
        Self::C,
        Self::Cxx,
        Self::M,
        Self::H,
        Self::F,
        Self::S,
        Self::Swig,
        Self::SwigCxx,
        Self::Syso,
        Self::TestGo,
        Self::XTestGo,
    ];

    /// The name of the list in Go's `build.Package` and in the output of
    /// `go list`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Go => "GoFiles",
            Self::Cgo => "CgoFiles",
            Self::IgnoredGo => "IgnoredGoFiles",
            Self::IgnoredOther => "IgnoredOtherFiles",
            Self::C => "CFiles",
            Self::Cxx => "CXXFiles",
            Self::M => "MFiles",
            Self::H => "HFiles",
            Self::F => "FFiles",
            Self::S => "SFiles",
            Self::Swig => "SwigFiles",
            Self::SwigCxx => "SwigCXXFiles",
            Self::Syso => "SysoFiles",
            Self::TestGo => "TestGoFiles",
            Self::XTestGo => "XTestGoFiles",
            Self::InvalidGo => "InvalidGoFiles",
        }
    }
}

/// What kind of source file a name is, by its extension.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// `.go`.
    Go,
    /// `.syso`, an object file. It is never read.
    Syso,
    /// `.S` and `.sx`, assembly for the C compiler: a source of the
    /// package only when it uses cgo.
    CgoAssembly,
    /// A file for cgo, the assembler or SWIG, and the list it is for.
    Other(List),
}

impl Kind {
    /// The kind of the file `name`, or `None` for a file that is no source
    /// of a package.
    #[must_use]
    pub fn of(name: &str) -> Option<Self> {
        let (_, extension) = name.rsplit_once('.')?;
        let list = match extension {
            "go" => return Some(Self::Go),
            "syso" => return Some(Self::Syso),
            "S" | "sx" => return Some(Self::CgoAssembly),
            "c" => List::C,
            "cc" | "cpp" | "cxx" => List::Cxx,
            "m" => List::M,
            "h" | "hh" | "hpp" | "hxx" => List::H,
            "f" | "F" | "for" | "f90" => List::F,
            "s" => List::S,
            "swig" => List::Swig,
            "swigcxx" => List::SwigCxx,
            _ => return None,
        };
        Some(Self::Other(list))
    }
}

/// The parts of a package that import and embed: the package itself, its
/// tests, and the tests in the package `x_test`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Part {
    /// The files that are no tests.
    Package,
    /// The `_test.go` files of the package itself.
    Test,
    /// The `_test.go` files of the package `x_test`.
    XTest,
}

/// What a declaration that a package collects from its files is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Declared {
    /// An import path.
    Import,
    /// A pattern of a `//go:embed` line.
    Embed,
}
