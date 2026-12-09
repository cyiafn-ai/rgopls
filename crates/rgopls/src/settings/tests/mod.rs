//! Tests of the settings.

mod agree;
mod changed;
mod order;

/// Compares `answer` with the answers gopls gave for inputs built at
/// random, when the variable `named` names the file the recorder wrote
/// them to: more than `least` records, each with every answer gopls
/// was seen to give.
fn agrees_on_file<F: FnMut(&[u8]) -> String>(named: &str, least: usize, answer: F) {
    let count = recorded::compare_file_among(named, answer).unwrap();
    assert!(
        count.is_none_or(|count| count > least),
        "only {count:?} records"
    );
}
