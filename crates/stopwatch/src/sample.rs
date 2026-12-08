//! Input that benchmarks of more than one crate share.

/// The text of a Go file with `functions` functions of two lines each.
///
/// An editor that sends whole files sends such a text for every edit,
/// so it stands for the largest thing a server reads often. It has a
/// tab, quotes and line ends, which JSON escapes.
#[must_use]
pub fn go_file(functions: usize) -> String {
    let mut source = String::from("package a\n\nimport \"fmt\"\n\n");
    for index in 0..functions {
        let number = index.to_string();
        let pieces = [
            "func F",
            &number,
            "(x int) string {\n\treturn fmt.Sprintf(\"%d: %q\", x, \"v",
            &number,
            "\")\n}\n\n",
        ];
        for piece in pieces {
            source.push_str(piece);
        }
    }
    source
}

#[cfg(test)]
mod tests {
    use super::go_file;

    #[test]
    fn a_file_has_its_header_and_one_function_for_each_number() {
        assert_eq!(go_file(0), "package a\n\nimport \"fmt\"\n\n");
        let two = go_file(2);
        let second = "func F1(x int) string {\n\treturn fmt.Sprintf(\"%d: %q\", x, \"v1\")\n}\n\n";
        assert!(two.ends_with(second), "{two}");
        assert_eq!(two.matches("func F").count(), 2);
    }
}
