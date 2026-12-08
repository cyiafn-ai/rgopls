//! The comparison with Go's own parser and printer.

use super::{compare_recorded, dump};

/// With `GOMODFILE_FIXTURES` naming the file that `tools/gofixtures`
/// writes, every text there gets the answer Go gave: the same error at
/// the same place, or the same tree and the same formatted file.
#[test]
fn fixtures_agree_with_go() {
    compare_recorded("GOMODFILE_FIXTURES", dump);
}
