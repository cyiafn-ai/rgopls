//! The role each byte of a text plays in its words, as gopls's fuzzy
//! `RuneRoles` sees it.

/// What a byte is in the words of a text.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    /// No part of a word: white space, `_` and other punctuation.
    None,
    /// A `.` or `:`, which separates segments.
    Sep,
    /// A lower-case letter, a digit or a non-ASCII byte after the first
    /// byte of its word.
    Tail,
    /// An upper-case letter that follows another one and starts no word,
    /// as the `B` of `ABc` and the `C` of `ABC`.
    UcTail,
    /// The first byte of a word.
    Head,
}

/// What a byte is on its own.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Class {
    None,
    Punct,
    Lower,
    Upper,
}

/// The class of `byte`. Every byte outside ASCII counts as lower case,
/// so the bytes of a non-ASCII character continue a word.
const fn class(byte: u8) -> Class {
    match byte {
        b'.' | b'/' | b':' => Class::Punct,
        b'0'..=b'9' | b'a'..=b'z' | 0x80..=0xFF => Class::Lower,
        b'A'..=b'Z' => Class::Upper,
        _ => Class::None,
    }
}

/// Writes the role of each byte of `text` to `out`, which it empties
/// first.
pub fn roles(text: &[u8], out: &mut Vec<Role>) {
    out.clear();
    let (mut prev, mut prev2) = (Class::None, Class::None);
    for (at, &byte) in text.iter().enumerate() {
        let class = class(byte);
        let role = match class {
            Class::Lower if matches!(prev, Class::None | Class::Punct) => Role::Head,
            Class::Lower => Role::Tail,
            Class::Upper if prev == Class::Upper && at + 1 == text.len() => Role::UcTail,
            Class::Upper => Role::Head,
            Class::Punct if matches!(byte, b'.' | b':') => Role::Sep,
            Class::Punct | Class::None => Role::None,
        };
        if class != Class::Lower && prev2 == Class::Upper {
            demote(out);
        }
        out.push(role);
        prev2 = prev;
        prev = class;
    }
}

/// Makes the last of the roles so far a tail when it and the one before
/// it are both capitals in one word: the `B` of `ABC` or `AB.` starts no
/// word.
fn demote(roles: &mut [Role]) {
    if let [.., before, last] = roles
        && *last == Role::Head
        && matches!(before, Role::Head | Role::UcTail)
    {
        *last = Role::UcTail;
    }
}

#[cfg(test)]
mod tests {
    use super::{Role, roles};

    #[test]
    fn capitals_in_a_row_are_one_word() {
        let mut out = Vec::new();
        roles(b"fooBAR.baz_X", &mut out);
        let (head, tail, upper) = (Role::Head, Role::Tail, Role::UcTail);
        let want = [
            head,
            tail,
            tail,
            head,
            upper,
            upper,
            Role::Sep,
            head,
            tail,
            tail,
            Role::None,
            head,
        ];
        assert_eq!(out, want);
    }
}
