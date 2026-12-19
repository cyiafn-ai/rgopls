//! The JSON of completion items as gopls writes them: its
//! `toProtocolCompletionItems` and the list around them.

use protocol::Range;

use super::diagnostics::write_range;
use super::options::{Ability, Options as Editor};
use crate::golang::File;
use crate::golang::completion::{Item, LabelDetails, Surrounding, Switches};

/// How many items below other candidates gopls lists at most.
const MAX_DEEP: usize = 3;

/// What the editor takes, as the items are written for it.
pub(super) struct Form<'a> {
    /// The settings: whether items below other candidates are listed
    /// and whether the text to insert is a snippet.
    pub switches: Switches,
    /// What the editor takes: edits that insert or replace, the parts
    /// of labels, tags or a mark for deprecated items.
    pub editor: &'a Editor,
    /// Documentation is Markdown.
    pub markdown: bool,
    /// Where doc links point.
    pub link_target: &'a str,
}

/// The JSON of the items: gopls's `toProtocolCompletionItems` and the
/// list around them. Nothing where a range has no place in the file.
pub(super) fn written(
    items: &[Item],
    surrounding: &Surrounding,
    file: &File,
    form: &Form<'_>,
    incomplete: bool,
) -> Option<String> {
    let replace = file.range(surrounding.start, surrounding.end)?;
    let insert = file.range(surrounding.start, surrounding.cursor)?;
    let suffix = surrounding.suffix();
    let mut out = String::with_capacity(256 * items.len() + 40);
    out.push_str("{\"isIncomplete\":");
    out.push_str(if incomplete { "true" } else { "false" });
    out.push_str(",\"items\":[");
    let mut deep = 0;
    let mut first = true;
    for (i, item) in items.iter().enumerate() {
        if item.depth > 0 {
            if !form.switches.has(Switches::DEEP) || deep >= MAX_DEEP {
                continue;
            }
            deep += 1;
        }
        let text = if form.switches.has(Switches::SNIPPETS) {
            item.snippet()
        } else {
            &item.insert_text
        };
        if text.is_empty() {
            continue;
        }
        if !first {
            out.push(',');
        }
        first = false;
        let ranges = (
            if suffix.is_empty() || text.contains(suffix) {
                replace
            } else {
                insert
            },
            replace,
        );
        write_item(&mut out, file, item, (i, text, ranges), form)?;
    }
    out.push_str("]}");
    Some(out)
}

/// Where an item is in the list and what it puts where: its index, the
/// text, and the ranges to insert and to replace.
type Placed<'t> = (usize, &'t str, (Range, Range));

/// Appends the JSON of `item`, the `i`th, which inserts `text` in the
/// ranges `ranges`, to insert and to replace.
fn write_item(
    out: &mut String,
    file: &File,
    item: &Item,
    (i, text, ranges): Placed<'_>,
    form: &Form<'_>,
) -> Option<()> {
    out.push_str("{\"label\":");
    json::write_str(out, &item.label);
    if form.editor.can(Ability::LabelDetails)
        && let Some(details) = &item.label_details
    {
        write_label_details(out, details);
    }
    out.push_str(",\"kind\":");
    out.push_str(&item.kind.number().to_string());
    let tags = form.editor.can(Ability::CompletionTags);
    if item.deprecated && tags {
        out.push_str(",\"tags\":[1]");
    }
    if !item.detail.is_empty() {
        out.push_str(",\"detail\":");
        json::write_str(out, &item.detail);
    }
    if !item.documentation.is_empty() {
        write_documentation(out, &item.documentation, form);
    }
    if item.deprecated && !tags && form.editor.can(Ability::CompletionDeprecated) {
        out.push_str(",\"deprecated\":true");
    }
    if i == 0 {
        out.push_str(",\"preselect\":true");
    }
    out.push_str(",\"sortText\":\"");
    let index = i.to_string();
    for _ in index.len()..5 {
        out.push('0');
    }
    out.push_str(&index);
    out.push('"');
    let filter = item.insert_text.trim_start_matches(['&', '*']);
    if !filter.is_empty() {
        out.push_str(",\"filterText\":");
        json::write_str(out, filter);
    }
    out.push_str(",\"insertTextFormat\":");
    out.push_str(if form.switches.has(Switches::SNIPPETS) {
        "2"
    } else {
        "1"
    });
    write_text_edit(out, text, ranges, form);
    write_edits(out, file, item)?;
    out.push('}');
    Some(())
}

/// Appends the parts of a label beside it.
fn write_label_details(out: &mut String, details: &LabelDetails) {
    out.push_str(",\"labelDetails\":{");
    let parts = [
        ("detail", &details.detail),
        ("description", &details.description),
    ];
    let mut first = true;
    for (name, value) in parts {
        if value.is_empty() {
            continue;
        }
        if !first {
            out.push(',');
        }
        first = false;
        json::write_str(out, name);
        out.push(':');
        json::write_str(out, value);
    }
    out.push('}');
}

/// Appends the documentation of an item, as Markdown with its doc links
/// to the site of `linkTarget` or as plain text.
fn write_documentation(out: &mut String, documentation: &str, form: &Form<'_>) {
    out.push_str(",\"documentation\":");
    if form.markdown {
        let target = form.link_target.as_bytes();
        let written = doccomment::parse(documentation.as_bytes()).markdown(target);
        out.push_str("{\"kind\":\"markdown\",\"value\":");
        json::write_str(out, &String::from_utf8_lossy(&written));
        out.push('}');
    } else {
        json::write_str(out, documentation);
    }
}

/// Appends the edit that puts `text` in place: one range, or the ranges
/// to insert and to replace for an editor that takes both.
fn write_text_edit(
    out: &mut String,
    text: &str,
    (insert, replace): (Range, Range),
    form: &Form<'_>,
) {
    out.push_str(",\"textEdit\":");
    if form.editor.can(Ability::InsertReplace) {
        out.push_str("{\"newText\":");
        json::write_str(out, text);
        out.push_str(",\"insert\":");
        write_range(out, insert);
        out.push_str(",\"replace\":");
        write_range(out, replace);
        out.push('}');
    } else {
        write_edit(out, replace, text);
    }
}

/// Appends one edit as gopls's `TextEdit` writes it: range first.
fn write_edit(out: &mut String, range: Range, text: &str) {
    out.push_str("{\"range\":");
    write_range(out, range);
    out.push_str(",\"newText\":");
    json::write_str(out, text);
    out.push('}');
}

/// Appends the edits an item makes beside the place, where it makes
/// any: those that import a package first. Nothing where a place is
/// not in the file.
fn write_edits(out: &mut String, file: &File, item: &Item) -> Option<()> {
    if item.import_edits.is_empty() && item.edits.is_empty() {
        return Some(());
    }
    let placed = item
        .edits
        .iter()
        .map(|(pos, new)| Some((file.range(*pos, *pos)?, new)))
        .collect::<Option<Vec<_>>>()?;
    let imports = item.import_edits.iter().map(|(range, new)| (*range, new));
    out.push_str(",\"additionalTextEdits\":[");
    for (at, (range, new)) in imports.chain(placed).enumerate() {
        if at > 0 {
            out.push(',');
        }
        write_edit(out, range, new);
    }
    out.push(']');
    Some(())
}
