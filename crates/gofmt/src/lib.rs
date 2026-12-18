//! Go's `go/printer` and `go/format`: a syntax tree written as gofmt
//! writes it, byte for byte.
//!
//! The tree is [`gosyntax::ast::Tree`], as [`gosyntax::parser`] makes it
//! of a source text. The printer reads the text too: a node keeps the
//! place of its name or literal, not a copy.

mod format;
mod imports;
mod printer;
#[cfg(test)]
mod tests;

pub use format::{FormatError, source};
pub use printer::{
    Source, TooDeep, print_bare, print_commented, print_decl, print_expr, print_file, print_stmt,
    print_type_spec,
};

/// Go's `printer.Mode`: flags that change the output.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mode(u32);

impl Mode {
    /// No flag: cells are padded with tabs, also for indentation.
    pub const NONE: Self = Self(0);
    /// Go's `RawFormat`: no tab writer, so nothing is aligned and a cell
    /// ends in one tab. [`Mode::USE_SPACES`] has no effect with it.
    pub const RAW_FORMAT: Self = Self(1);
    /// Go's `TabIndent`: tabs for indentation whatever
    /// [`Mode::USE_SPACES`] says.
    pub const TAB_INDENT: Self = Self(2);
    /// Go's `UseSpaces`: cells are padded with blanks.
    pub const USE_SPACES: Self = Self(4);
    /// Go's unexported `normalizeNumbers`, which gofmt sets: number
    /// literals get a lower case prefix and exponent, and an imaginary
    /// literal of decimal digits loses its leading zeros.
    pub const NORMALIZE_NUMBERS: Self = Self(1 << 30);

    /// The flags that the bits of Go's `printer.Mode` name.
    #[must_use]
    pub const fn from_bits(bits: u32) -> Self {
        Self(bits)
    }

    /// Whether every flag of `other` is set.
    #[must_use]
    pub const fn has(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    /// The flags of both.
    #[must_use]
    pub const fn with(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

/// Go's `printer.Config`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Config {
    /// The flags.
    pub mode: Mode,
    /// The width of a tab, for the alignment of cells.
    pub tabwidth: usize,
    /// How many tabs every line starts with, besides its own
    /// indentation. `format.Source` makes it -1 for a list of statements,
    /// which it prints as the body of a function.
    pub indent: isize,
}

impl Config {
    /// What `printer.Fprint` uses: no flags, a tab width of 8.
    pub const DEFAULT: Self = Self {
        mode: Mode::NONE,
        tabwidth: 8,
        indent: 0,
    };

    /// What gofmt and `format.Source` use.
    pub const GOFMT: Self = Self {
        mode: Mode::USE_SPACES
            .with(Mode::TAB_INDENT)
            .with(Mode::NORMALIZE_NUMBERS),
        tabwidth: 8,
        indent: 0,
    };
}
