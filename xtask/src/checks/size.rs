//! Keeps source files small enough to read, and to load into context, whole.

use super::{RustFile, Violation};

/// The most lines a Rust source file may have.
const MAX_LINES: usize = 500;

pub fn scan(file: &RustFile<'_>) -> Vec<Violation> {
    let lines = file.text.lines().count();
    if lines <= MAX_LINES {
        return Vec::new();
    }
    let message =
        format!("{lines} lines; split the file into focused modules of at most {MAX_LINES}");
    vec![Violation::new(file.path, MAX_LINES + 1, "size", message)]
}

#[cfg(test)]
mod tests {
    use super::{MAX_LINES, scan};
    use crate::checks::testing::{lines, rust_file};

    #[test]
    fn only_files_over_the_limit_are_reported() {
        let at_limit = "x\n".repeat(MAX_LINES);
        let over_limit = "x\n".repeat(MAX_LINES + 1);
        assert!(
            scan(&rust_file("a.rs", &at_limit)).is_empty(),
            "the limit itself is fine"
        );
        assert_eq!(
            lines(&scan(&rust_file("a.rs", &over_limit))),
            [MAX_LINES + 1]
        );
    }
}
