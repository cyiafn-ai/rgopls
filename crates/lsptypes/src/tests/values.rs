//! The readers of [`Value`], which a handler reads decoded parameters
//! with.

use crate::{Tree, TypeId, Value, decode};

/// A code action that has a value of every kind.
const ACTION: &[u8] = br#"{"title":"t","isPreferred":true,"diagnostics":[{"range":{"start":{"line":3,"character":4}},"message":"m","code":7},{}],"edit":{"changes":{"file:///a":[],"file://b":null}},"command":{"arguments":[1,{"a":null}]},"data":{"x":1}}"#;

fn decoded<'a>(name: &str, params: &'a [u8]) -> Tree<'a> {
    let kind = TypeId::named(name).unwrap();
    let tree = decode(kind, params).unwrap();
    assert_eq!(tree.root().kind(), kind);
    tree
}

fn field<'t, 'a>(value: Value<'t, 'a>, name: &str) -> Value<'t, 'a> {
    value.field(name).unwrap()
}

#[test]
fn scalars_are_read_as_their_types() {
    let tree = decoded("CodeAction", ACTION);
    let root = tree.root();
    assert_eq!(field(root, "title").text(), "t");
    assert!(field(root, "isPreferred").bool());
    assert_eq!(field(root, "kind").text(), "");
    assert!(field(root, "kind").is_nil());
    assert!(!field(root, "title").is_nil());
    let diagnostics: Vec<_> = field(root, "diagnostics").items().collect();
    let [first, second] = diagnostics.as_slice() else {
        panic!("{diagnostics:?}");
    };
    let start = field(field(*first, "range"), "start");
    assert_eq!(field(start, "line").int(), 3);
    assert_eq!(field(start, "character").int(), 4);
    assert_eq!(field(*first, "code").raw(), Some(&b"7"[..]));
    assert_eq!(field(*second, "code").raw(), None);
    let colors = decoded("ColorPresentationParams", br#"{"color":{"red":0.5}}"#);
    let color = field(colors.root(), "color");
    assert_eq!(field(color, "red").float().to_bits(), 0.5_f64.to_bits());
    assert_eq!(field(color, "blue").float().to_bits(), 0);
}

#[test]
fn a_union_tells_which_alternative_it_holds() {
    let tree = decoded("CodeAction", ACTION);
    let diagnostics: Vec<_> = field(tree.root(), "diagnostics").items().collect();
    let [first, second] = diagnostics.as_slice() else {
        panic!("{diagnostics:?}");
    };
    // The alternatives of a message are a `MarkupContent` and a string.
    let (alt, held) = field(*first, "message").choice().unwrap();
    assert_eq!((alt, held.text()), (1, "m"));
    assert!(field(*second, "message").choice().is_none());
    assert!(field(*second, "message").is_nil());
}

#[test]
fn a_pointer_is_nil_or_points_to_its_value() {
    let tree = decoded("CodeAction", ACTION);
    let root = tree.root();
    let edit = field(root, "edit");
    assert!(edit.pointee().is_some());
    // The fields behind a pointer are read through it.
    let changes: Vec<_> = field(edit, "changes").entries().collect();
    let [(first, empty), (second, none)] = changes.as_slice() else {
        panic!("{changes:?}");
    };
    assert_eq!((*first, *second), ("file:///a", "file:///b"));
    assert!(!empty.is_nil());
    assert!(none.is_nil());
    assert_eq!((empty.items().len(), none.items().len()), (0, 0));
    let arguments = field(field(root, "command"), "arguments");
    let arguments: Vec<_> = arguments.items().map(Value::raw).collect();
    assert_eq!(arguments, [Some(&b"1"[..]), Some(&br#"{"a":null}"#[..])]);
    let data = field(root, "data").pointee().unwrap();
    assert_eq!(data.raw(), Some(&br#"{"x":1}"#[..]));
    // A nil pointer points to nothing, and its fields read as zero.
    let disabled = field(root, "disabled");
    assert!(disabled.is_nil());
    assert!(disabled.pointee().is_none());
    assert_eq!(field(disabled, "reason").text(), "");
}

#[test]
fn a_string_asked_for_another_type_is_zero() {
    let tree = decoded("CodeAction", ACTION);
    let title = field(tree.root(), "title");
    assert_eq!((title.int(), title.bool()), (0, false));
    assert_eq!(title.float().to_bits(), 0);
    assert_eq!(title.raw(), None);
    let parts = (title.items().len(), title.entries().len());
    assert_eq!((parts, title.fields().len()), ((0, 0), 0));
    assert!(title.choice().is_none());
    assert!(title.pointee().is_none());
}

#[test]
fn a_struct_has_its_fields_and_no_others() {
    let tree = decoded("CodeAction", ACTION);
    let root = tree.root();
    assert!(root.field("nope").is_none());
    assert!(root.field("TITLE").is_none());
    assert_eq!(field(root, "isPreferred").text(), "");
    assert_eq!(field(root, "diagnostics").text(), "");
    assert_eq!(root.fields().len(), 9);
}

#[test]
fn a_field_is_found_by_its_number_too() {
    let tree = decoded("CodeAction", ACTION);
    let root = tree.root();
    for (index, (_, value)) in root.fields().enumerate() {
        let numbered = root.nth(index).unwrap();
        assert_eq!(numbered.kind(), value.kind(), "{index}");
        assert_eq!(numbered.text(), value.text(), "{index}");
        assert_eq!(numbered.is_nil(), value.is_nil(), "{index}");
    }
    assert_eq!(root.nth(0).unwrap().text(), "t");
    assert!(root.nth(9).is_none());
    // A place that holds no struct has no fields.
    assert!(root.nth(0).unwrap().nth(0).is_none());
}

#[test]
fn a_path_of_names_leads_to_a_field_inside() {
    let params = br#"{"capabilities":{"textDocument":{"rename":{"prepareSupport":true}}}}"#;
    let tree = decoded("ParamInitialize", params);
    let root = tree.root();
    let prepares = ["capabilities", "textDocument", "rename", "prepareSupport"];
    assert!(root.at(&prepares).is_some_and(Value::bool));
    assert_eq!(root.at(&[]).map(Value::kind), Some(root.kind()));
    // A field that no JSON was read into is Go's zero value.
    let asks = root.at(&["capabilities", "workspace", "configuration"]);
    assert_eq!(asks.map(Value::bool), Some(false));
    // Behind a nil pointer every field is the zero value too.
    let hover = ["capabilities", "textDocument", "hover"];
    assert!(root.at(&hover).is_some_and(Value::is_nil));
    let formats = root.at(&[&hover[..], &["contentFormat"]].concat());
    assert_eq!(formats.map(|formats| formats.items().len()), Some(0));
    // A bool has no fields.
    assert!(root.at(&[&prepares[..], &["x"]].concat()).is_none());
    assert!(root.at(&["capabilities", "nope", "rename"]).is_none());
}

#[test]
fn a_tree_weighs_what_it_owns() {
    let plain = decoded("CodeAction", br#"{"title":"abcdefgh"}"#);
    let escaped = decoded("CodeAction", br#"{"title":"abcdefg\n"}"#);
    // A string with an escape is a copy, and one without is borrowed.
    assert!(plain.heap_bytes() >= size_of::<usize>(), "{plain:?}");
    assert!(
        escaped.heap_bytes() >= plain.heap_bytes() + 8,
        "{escaped:?}"
    );
}
