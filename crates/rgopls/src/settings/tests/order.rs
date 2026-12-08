//! What `Settings::set` does where gopls does one thing or another,
//! by the order in which Go happens to walk a map: here it is always
//! the order of the text.

use std::collections::BTreeMap;

use super::super::{Choice, Flag, Settings, Switches};

/// The settings after `text`, a JSON value, is read into the defaults,
/// and the message for it.
fn set(text: &str) -> (Settings, Option<String>) {
    let mut settings = Settings::default();
    let message = settings.set(&json::parse(text.as_bytes()).unwrap());
    (settings, message)
}

#[test]
fn of_two_spellings_of_a_name_the_later_is_set() {
    let (settings, message) = set(r#"{"a.matcher":"CaseSensitive","b.matcher":"CaseInsensitive"}"#);
    assert_eq!(settings.choice(Choice::MATCHER), "CaseInsensitive");
    let duplicate = "Invalid settings: duplicate value for matcher";
    assert_eq!(message.as_deref(), Some(duplicate));
}

#[test]
fn of_a_member_written_twice_the_last_value_counts() {
    let (settings, message) = set(r#"{"gofumpt":1,"gofumpt":true}"#);
    assert!(settings.flag(Flag::GOFUMPT));
    assert_eq!(message, None);
    let (settings, message) = set(r#"{"hints":{"b":1,"a":true,"b":false}}"#);
    let hints = BTreeMap::from([("a".to_owned(), true), ("b".to_owned(), false)]);
    assert_eq!(settings.switches(Switches::HINTS), &hints);
    assert_eq!(message, None);
}

#[test]
fn of_two_wrong_members_the_first_is_reported() {
    let (_, message) = set(r#"{"hints":{"b":"x","a":1}}"#);
    let first =
        r#"Invalid settings: setting option "hints": invalid type string for object field "b""#;
    assert_eq!(message.as_deref(), Some(first));
    // A member written twice has the place of the first.
    let (_, message) = set(r#"{"hints":{"b":true,"a":1,"b":"x"}}"#);
    assert_eq!(message.as_deref(), Some(first));
}

#[test]
fn what_comes_before_a_wrong_variable_is_set() {
    let (settings, message) = set(r#"{"env":{"A":"1","B":2,"C":"3"}}"#);
    assert_eq!(
        settings.env(),
        &BTreeMap::from([("A".to_owned(), "1".to_owned())])
    );
    let wrong =
        r#"Invalid settings: setting option "env": invalid map value float64 (want string)"#;
    assert_eq!(message.as_deref(), Some(wrong));
}
