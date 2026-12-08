//! Replacement templates: `$1`, `${1}`, `$name`, `${name}` and `$$`, as
//! Go's `Regexp.Expand` reads them.

use crate::vm::UNSET;

/// The span of group `group` in a match's capture slots, if the group took
/// part in the match.
pub fn group(slots: &[usize], group: usize) -> Option<(usize, usize)> {
    let start = *slots.get(group.checked_mul(2)?)?;
    let end = *slots.get(group.checked_mul(2)?.checked_add(1)?)?;
    (start != UNSET && end != UNSET).then_some((start, end))
}

/// A `$` reference in a template.
struct Reference<'t> {
    /// The group's name, which may be a number.
    name: &'t str,
    /// The group's number, if the name is one.
    number: Option<usize>,
    /// The template after the reference.
    rest: &'t str,
}

/// Reads the reference at the start of `text`, which follows a `$`: a name
/// of letters, digits and underscores, with or without braces around it.
fn reference(text: &str) -> Option<Reference<'_>> {
    let braced = text.strip_prefix('{');
    let body = braced.unwrap_or(text);
    let word = |ch: char| ch == '_' || gounicode::is_letter(ch) || gounicode::is_digit(ch);
    let length = body.find(|ch| !word(ch)).unwrap_or(body.len());
    let (name, after) = body.split_at_checked(length)?;
    if name.is_empty() {
        return None;
    }
    let rest = if braced.is_some() {
        after.strip_prefix('}')?
    } else {
        after
    };
    let digits = name.bytes().try_fold(0_usize, |number, byte| {
        let more = byte.is_ascii_digit() && number < 100_000_000;
        more.then(|| number * 10 + usize::from(byte - b'0'))
    });
    let number = digits.filter(|_| name.len() == 1 || !name.starts_with('0'));
    Some(Reference { name, number, rest })
}

/// The span of the first group called `name` that took part in the match.
fn by_name(name: &str, slots: &[usize], names: &[String]) -> Option<(usize, usize)> {
    let numbers = names.iter().enumerate().filter(|(_, known)| *known == name);
    numbers
        .map(|(number, _)| number)
        .find_map(|number| group(slots, number))
}

/// Appends `template` to `out`, with each reference replaced by the text
/// of its group in `haystack`. `slots` are the capture slots of the match
/// and `names` the group names by number. A group that is unknown or took
/// no part in the match is replaced by nothing, and a `$` that starts no
/// reference stays as it is.
pub fn expand(out: &mut String, template: &str, haystack: &str, slots: &[usize], names: &[String]) {
    let mut template = template;
    while let Some((before, after)) = template.split_once('$') {
        out.push_str(before);
        template = after;
        if let Some(rest) = after.strip_prefix('$') {
            out.push('$');
            template = rest;
            continue;
        }
        let Some(found) = reference(after) else {
            out.push('$');
            continue;
        };
        template = found.rest;
        let span = found.number.map_or_else(
            || by_name(found.name, slots, names),
            |number| group(slots, number),
        );
        let text = span.and_then(|(start, end)| haystack.get(start..end));
        out.push_str(text.unwrap_or_default());
    }
    out.push_str(template);
}
