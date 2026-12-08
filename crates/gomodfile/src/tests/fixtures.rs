//! The comparison with Go's own parser and printer.

use std::{env, fs};

use gosyntax::literal::unquote_bytes;

use super::dump;

/// With `GOMODFILE_FIXTURES` naming the file that `tools/gofixtures`
/// writes, every text there gets the answer Go gave: the same error at
/// the same place, or the same tree and the same formatted file.
#[test]
fn fixtures_agree_with_go() {
    let Some(path) = env::var_os("GOMODFILE_FIXTURES") else {
        return;
    };
    let recorded = fs::read(path).unwrap();
    let mut different = Vec::new();
    let mut count = 0_usize;
    for record in recorded.split(|&byte| byte == b'\n') {
        let Some(tab) = record.iter().position(|&byte| byte == b'\t') else {
            continue;
        };
        let (text, want) = record.split_at(tab);
        let text = unquote_bytes(text).unwrap();
        let want = unquote_bytes(&want[1..]).unwrap();
        count += 1;
        let got = dump(&text);
        if got.as_bytes() != &*want && different.len() < 5 {
            let want = String::from_utf8_lossy(&want).into_owned();
            different.push(format!(
                "{}\n  go:   {want}\n  rust: {got}",
                text.escape_ascii()
            ));
        }
    }
    assert!(different.is_empty(), "{}", different.join("\n"));
    assert!(count > 100_000, "only {count} records");
}
