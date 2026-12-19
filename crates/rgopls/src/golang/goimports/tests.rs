//! The edits that add an import against gopls's
//! `ComputeImportFixEdits`.

use std::fmt::Write as _;

use gosyntax::literal::quote;
use protocol::Mapper;

use super::super::tests::question;
use super::{Declined, Prefix};

/// What gopls answers for six imports added to each of 20 files with
/// imports of every shape: `record.sh seeds` writes it. 18 are declined:
/// own-line comments between specs and imports on the package line.
const FIXED: &[u8] = include_bytes!("fixed.tsv");

/// The answer for a record, `None` where the edits are declined: each
/// edit a line of its range and its quoted text.
fn fixed(input: &[u8]) -> Option<String> {
    let (words, src) = question(input);
    let (name, path) = words.split_once(' ')?;
    let prefix = match Prefix::read(src) {
        Ok(prefix) => prefix,
        Err(Declined::Unparsed(error)) => return Some(format!("error: {error}")),
        Err(Declined::Unbuilt) => return None,
    };
    let fixed = prefix.add(name, path).ok()?;
    let mapper = Mapper::new(prefix.left());
    let mut out = String::new();
    for edit in fixed.edits {
        let range = mapper.offset_range(edit.start, edit.end).ok()?;
        let (start, end) = (range.start, range.end);
        let new = quote(&edit.new);
        writeln!(
            out,
            "{}:{}-{}:{} {new}",
            start.line, start.character, end.line, end.character
        )
        .ok()?;
    }
    Some(out)
}

#[test]
fn the_seeds_import_as_in_gopls() {
    let compared = recorded::compare_partial(FIXED, fixed).unwrap();
    assert_eq!((compared.records, compared.unanswered), (120, 18));
}

#[test]
fn imports_agree() {
    let Some(recorded) = recorded::file("RGOPLS_IMPORTFIX").unwrap() else {
        return;
    };
    let compared = recorded::compare_partial(&recorded, fixed).unwrap();
    assert!(compared.records >= 30_000, "{compared:?}");
    assert!(compared.unanswered <= 14_469, "{compared:?}");
}
