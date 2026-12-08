//! Argument lists and what gopls makes of them, as
//! `../../../tools/gofixtures` records it.

use gosyntax::literal::{quote, unquote};

use super::super::decide;

/// The words of `list`, each quoted, with spaces between.
fn quoted<I, S>(list: I) -> String
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let quoted: Vec<String> = list.into_iter().map(|word| quote(word.as_ref())).collect();
    quoted.join(" ")
}

/// The answer for the argument list in `input`, in the form that the
/// recorder writes for gopls: the command that would run, with the flags
/// set and the arguments left, or the exit code and what is printed. A
/// command that is built and only prints is run, as the recorder runs
/// it. Only what is not built exits with 1.
fn answer(input: &[u8]) -> String {
    let input = str::from_utf8(input).unwrap();
    let words = input.split(' ').filter(|word| !word.is_empty());
    let words: Vec<String> = words
        .map(|word| unquote(word).unwrap().into_owned())
        .collect();
    let args: Vec<&str> = words.iter().map(String::as_str).collect();
    let exit = match decide(&args).map(|run| (crate::run(&run), run)) {
        Ok((exit, _)) if exit.code != 1 => exit,
        Ok((_, run)) => {
            let set = run
                .flags
                .iter()
                .map(|flag| format!("-{}={}", flag.name, flag.value));
            let (flags, args) = (quoted(set), quoted(&run.args));
            return format!("run {}\nflags {flags}\nargs {args}", run.command.path);
        }
        Err(exit) => exit,
    };
    let (out, err) = (quote(&exit.out), quote(&exit.err));
    format!("exit {}\nout {out}\nerr {err}", exit.code)
}

/// Every seed of the recorder gets the answer of gopls. `record.sh seeds`
/// writes the file.
#[test]
fn the_seeds_get_the_answers_of_gopls() {
    let recorded = include_bytes!("lines.tsv");
    assert_eq!(recorded::compare(recorded, answer), Ok(199));
}

/// With `RGOPLS_LINES` naming the file that `record.sh all` writes, every
/// argument list there gets the answer of gopls.
#[test]
fn lines_agree_with_gopls() {
    let count = recorded::compare_file("RGOPLS_LINES", answer).unwrap();
    assert!(count.is_none_or(|count| count > 30_000), "{count:?}");
}
