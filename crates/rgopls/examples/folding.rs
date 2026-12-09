//! Times the folding ranges of a Go file, and prints one line per case
//! in the form of the `stopwatch` crate.
//!
//! The file is made up: `count` functions, each with a comment of two
//! lines, a call with a raw string, a switch and a composite literal.
//! `fold/parse/N` parses the file and folds it, which is the answer
//! after a change. `fold/N` folds a file that is parsed, which is the
//! answer when nothing changed. The work of a case is the number of
//! its ranges.
//!
//! `record.sh bench` in `tools/gofixtures` times gopls's
//! `golang.FoldingRange` on the same files: with a file it has not
//! parsed, and with one it has.

use std::fmt::Write as _;
use std::io;

use rgopls::golang::{File, folding};

/// A Go file of `count` functions. `dump/bench.go` makes the same.
fn text(count: usize) -> String {
    let mut text = "package p\n\nimport (\n\t\"fmt\"\n\t\"os\"\n)\n".to_owned();
    for index in 0..count {
        write!(
            text,
            "\n// F{index} does a thing.\n// It has two lines of comment.\n\
             func F{index}(a int, b string) (int, error) {{\n\tif a > {index} {{\n\
             \t\treturn fmt.Fprintf(os.Stdout, `%d\n%s`, a, b)\n\t}}\n\tswitch b {{\n\
             \tcase \"x\":\n\t\treturn 0, nil\n\tdefault:\n\t\tv := []int{{\n\t\t\t1,\n\
             \t\t\t2,\n\t\t}}\n\t\treturn len(v), nil\n\t}}\n}}\n"
        )
        .unwrap_or_default();
    }
    text
}

fn main() -> io::Result<()> {
    for count in [100, 2000] {
        let text = text(count);
        let cold = || folding::ranges(&File::parse(text.as_bytes()), false).len();
        stopwatch::report(&format!("fold/parse/{count}"), cold)?;
        let file = File::parse(text.as_bytes());
        let warm = || folding::ranges(&file, false).len();
        stopwatch::report(&format!("fold/{count}"), warm)?;
    }
    Ok(())
}
