//! Whether the settings of a folder count as changed, against
//! gopls's `reflect.DeepEqual` of the options before and after the
//! editor says that its settings changed.

use json::Value;

use super::super::Settings;

/// gopls's answers for changes of settings written by hand.
/// `tools/gofixtures/record.sh seeds` writes them.
const SEEDS: &[u8] = include_bytes!("changes.tsv");

/// What gopls would say of the four values in the JSON array `input`:
/// the settings `initialize` carries, the answer for a folder when its
/// view is made, and the answers for no folder and for the folder
/// after the editor said that its settings changed. `same` if the
/// folder has the settings it had, `changed` otherwise.
fn answer(input: &[u8]) -> String {
    let steps = match json::parse(input) {
        Ok(Value::Array(steps)) if steps.len() == 4 => steps,
        _ => return "the input is no array of four".to_owned(),
    };
    let set = |from: &Settings, value: &Value<'_>| {
        let mut settings = from.inherited();
        // What is refused is of no interest here.
        let _refused = settings.set(value);
        settings
    };
    let session = set(&Settings::default(), &steps[0]);
    let folder = set(&session, &steps[1]);
    let session = set(&session, &steps[2]);
    let same = folder == set(&session, &steps[3]);
    if same { "same" } else { "changed" }.to_owned()
}

#[test]
fn the_settings_of_a_folder_change_when_gopls_says_so() {
    assert_eq!(recorded::compare_among(SEEDS, answer), Ok(67));
}

/// Compares with the answers gopls gave for changes built at random,
/// when `RGOPLS_CHANGES` names the file `record.sh changes` wrote.
#[test]
fn changes_agree_with_gopls_on_recorded_inputs() {
    super::agrees_on_file("RGOPLS_CHANGES", 60_000, answer);
}

/// The settings gopls starts with have no map without members, so a
/// folder that sets nothing has the settings of its session.
#[test]
fn the_settings_at_the_start_equal_their_copy_for_a_folder() {
    let session = Settings::default();
    assert_eq!(session, session.inherited());
}
