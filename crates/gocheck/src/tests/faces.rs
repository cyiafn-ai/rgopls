//! What no record shows of interface types: what the checker leaves
//! in the store when it is done.

use super::deep::checked;

#[test]
fn a_store_notes_nothing_after_the_check() {
    let src = "package p\n\ntype I interface { m(); m(); int }\nvar a I\n";
    let reads = checked(src, |store, _| {
        let watch = store.types.watch();
        (watch.is_on(), watch.has_found())
    });
    assert_eq!(reads, Ok((false, false)));
}
