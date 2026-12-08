//! Bans the ways source code can dodge the gate: silencing lints, skipping
//! tests or formatting, compiling code out, and leaving work for later.

use super::{RustFile, Violation};
use crate::lexer::Token;

/// The name of this check in reports.
const CHECK: &str = "escape-hatch";

/// Identifiers that may not appear inside an attribute, and why.
const BANNED_IN_ATTRIBUTES: [(&str, &str); 11] = [
    ("allow", "lints may not be silenced; fix the code"),
    ("expect", "lints may not be silenced; fix the code"),
    (
        "warn",
        "lint levels are set only in the workspace Cargo.toml",
    ),
    (
        "deny",
        "lint levels are set only in the workspace Cargo.toml",
    ),
    (
        "forbid",
        "lint levels are set only in the workspace Cargo.toml",
    ),
    ("clippy", "clippy is configured only in clippy.toml"),
    ("rustfmt", "formatting may not be skipped"),
    ("ignore", "tests may not be skipped; fix or delete the test"),
    (
        "automatically_derived",
        "this attribute hides hand-written code from lints",
    ),
    (
        "path",
        "modules must live where the compiler looks for them",
    ),
    ("false", "code may not be compiled out; delete it instead"),
];

/// Words that mark work as left for later.
const DEFERRAL_MARKERS: [&str; 4] = ["TODO", "FIXME", "HACK", "XXX"];

pub fn scan(file: &RustFile<'_>) -> Vec<Violation> {
    let code = &file.tokens.code;
    let mut findings: Vec<(usize, String)> = Vec::new();
    let mut index = 0;
    while let Some(token) = code.get(index) {
        let rest = code.get(index + 1..).unwrap_or_default();
        if token.is_punct("#") {
            let attribute = attribute_body(rest);
            findings.extend(attribute_findings(attribute));
            index += attribute.len();
        } else if let Some(reason) =
            code_finding(index.checked_sub(1).and_then(|i| code.get(i)), token, rest)
        {
            findings.push((token.line, reason.to_owned()));
        }
        index += 1;
    }
    findings.extend(deferral_findings(&file.tokens.comments));
    findings
        .into_iter()
        .map(|(line, reason)| Violation::new(file.path, line, CHECK, reason))
        .collect()
}

/// The tokens of the attribute whose `#` was just consumed, up to its closing
/// bracket; empty if no attribute starts here.
fn attribute_body<'tokens, 'src>(rest: &'tokens [Token<'src>]) -> &'tokens [Token<'src>] {
    let inner = usize::from(rest.first().is_some_and(|token| token.is_punct("!")));
    if !rest.get(inner).is_some_and(|token| token.is_punct("[")) {
        return &[];
    }
    let mut depth = 0_usize;
    let end = rest.iter().position(|token| {
        if token.is_punct("[") {
            depth += 1;
        } else if token.is_punct("]") {
            depth = depth.saturating_sub(1);
        }
        depth == 0 && token.is_punct("]")
    });
    rest.get(..end.map_or(rest.len(), |end| end + 1))
        .unwrap_or_default()
}

fn attribute_findings(attribute: &[Token<'_>]) -> Vec<(usize, String)> {
    let mut findings = Vec::new();
    for (index, token) in attribute.iter().enumerate() {
        let banned = BANNED_IN_ATTRIBUTES
            .iter()
            .find(|(word, _)| token.is_ident(word));
        if let Some((word, reason)) = banned {
            findings.push((token.line, format!("`{word}` in an attribute: {reason}")));
        }
        let empty_any = token.is_ident("any")
            && attribute
                .get(index + 2)
                .is_some_and(|close| close.is_punct(")"));
        if empty_any {
            findings.push((
                token.line,
                "`any()` compiles code out; delete it instead".to_owned(),
            ));
        }
    }
    findings
}

/// Checks one token outside attributes, given its neighbours.
fn code_finding(
    previous: Option<&Token<'_>>,
    token: &Token<'_>,
    rest: &[Token<'_>],
) -> Option<&'static str> {
    let next_is = |symbol| rest.first().is_some_and(|next| next.is_punct(symbol));
    let named_item = previous.is_some_and(|before| {
        before.is_punct(".") || before.is_punct(":") || before.is_ident("fn")
    });
    if token.is_ident("include") && next_is("!") {
        Some("`include!` hides code from the checks; use a module")
    } else if (token.is_ident("allow") || token.is_ident("expect")) && next_is("(") && !named_item {
        Some("this looks like a lint level passed through a macro; lints may not be silenced")
    } else {
        None
    }
}

fn deferral_findings(comments: &[Token<'_>]) -> Vec<(usize, String)> {
    let mut findings = Vec::new();
    for comment in comments {
        for (offset, line) in comment.text.lines().enumerate() {
            let marker = DEFERRAL_MARKERS
                .iter()
                .find(|marker| has_word(line, marker));
            if let Some(marker) = marker {
                let reason = format!("`{marker}` defers work; finish it now or leave it out");
                findings.push((comment.line + offset, reason));
            }
        }
    }
    findings
}

/// Whether `word` occurs in `line` without letters or digits on either side.
fn has_word(line: &str, word: &str) -> bool {
    line.split(|separator: char| !separator.is_alphanumeric())
        .any(|part| part == word)
}

#[cfg(test)]
mod tests {
    use super::scan;
    use crate::checks::testing::{lines, rust_file};

    fn flagged_lines(source: &str) -> Vec<usize> {
        lines(&scan(&rust_file("a.rs", source)))
    }

    #[test]
    fn lint_levels_in_attributes_are_flagged() {
        let source = "#[allow(dead_code)]\n\
                      #![expect(unused)]\n\
                      #[cfg_attr(test, allow(clippy::unwrap_used))]\n\
                      #[warn(missing_docs)]\n\
                      #[deny(missing_docs)]\n\
                      #[clippy::cognitive_complexity = \"99\"]\n\
                      fn f() {}";
        assert_eq!(flagged_lines(source), [1, 2, 3, 3, 4, 5, 6]);
    }

    #[test]
    fn skipping_and_compiling_out_are_flagged() {
        let source = "#[rustfmt::skip]\n\
                      #[ignore]\n\
                      #[cfg(any())]\n\
                      #[cfg(false)]\n\
                      #[automatically_derived]\n\
                      #[path = \"elsewhere.rs\"]\n\
                      mod m;\n\
                      include!(\"generated.rs\");";
        assert_eq!(flagged_lines(source), [1, 2, 3, 4, 5, 6, 8]);
    }

    #[test]
    fn lint_levels_smuggled_through_macros_are_flagged() {
        assert_eq!(
            flagged_lines("attr!(allow(dead_code));\nattr!(expect(unused));"),
            [1, 2]
        );
    }

    #[test]
    fn deferred_work_is_flagged_in_comments_only() {
        let source = "// TODO: later\n\
                      /* fine\n   FIXME soon */\n\
                      let marker = \"TODO\";\n\
                      // TODOS and mastodon are words";
        assert_eq!(flagged_lines(source), [1, 3]);
    }

    #[test]
    fn ordinary_code_is_not_flagged() {
        let source = "#[derive(Debug)]\n\
                      #[cfg(any(unix, windows))]\n\
                      #[cfg(test)]\n\
                      #[doc = \"#[allow(x)]\"]\n\
                      #[must_use]\n\
                      fn expect(&self) { self.expect(1); Self::allow(2); parser.expect(\"x\"); }\n\
                      // #[allow(x)] in a comment is prose\n\
                      let text = \"#[allow(x)]\";";
        assert!(
            flagged_lines(source).is_empty(),
            "nothing here dodges the gate"
        );
    }
}
