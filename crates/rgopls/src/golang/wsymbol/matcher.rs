//! The matchers of a workspace symbol query: gopls's `buildMatcher`,
//! `parseQuery`, `matchExact`, `smartCase` and `comboMatcher`.

use gofuzzy::SymbolMatcher;
use gounicode::{lower_str, to_lower};

/// The setting `symbolMatcher`: how a query matches a symbol.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Matching {
    /// `Fuzzy`: gopls's fuzzy matcher of completion, by field of the
    /// query.
    Fuzzy,
    /// `FastFuzzy`, the default: the symbol matcher, by field.
    FastFuzzy,
    /// `CaseSensitive`: the whole query, as it is.
    CaseSensitive,
    /// `CaseInsensitive`: the whole query, in lower case.
    CaseInsensitive,
}

impl Matching {
    /// The matching that the setting's word names, as
    /// `rgopls::settings` keeps it.
    #[must_use]
    pub fn of_setting(word: &str) -> Self {
        match word {
            "Fuzzy" => Self::Fuzzy,
            "CaseSensitive" => Self::CaseSensitive,
            "CaseInsensitive" => Self::CaseInsensitive,
            _ => Self::FastFuzzy,
        }
    }
}

/// How one field of a query matches the text a symbol spells.
#[derive(Debug)]
enum Part {
    /// `^prefix`: the text starts with it.
    Prefix(Text),
    /// `'exact`, or a whole query matched exactly: the text holds it.
    Exact(Text),
    /// `suffix$`: the text ends with it.
    Suffix(Text),
    /// A field matched by gopls's fuzzy matcher.
    Fuzzy(gofuzzy::Matcher),
    /// A field matched by gopls's symbol matcher.
    Fast(Box<SymbolMatcher>),
}

/// The text a part looks for, and whether the symbol's text is put in
/// lower case first: gopls's `smartCase`, which does so for a text
/// without capitals.
#[derive(Debug)]
struct Text {
    /// The text.
    text: String,
    /// Whether the symbol's text is put in lower case.
    lower: bool,
}

impl Text {
    /// The text `text`, matched without regard to case if it is in
    /// lower case.
    fn smart(text: &str) -> Self {
        Self {
            lower: lower_str(text) == text,
            text: text.to_owned(),
        }
    }

    /// The text that `chunks` spell, in `joined`, in lower case if this
    /// text asks for that.
    fn join<'j>(&self, chunks: &[&str], joined: &'j mut String) -> &'j str {
        joined.clear();
        for chunk in chunks {
            if self.lower {
                joined.extend(chunk.chars().map(to_lower));
            } else {
                joined.push_str(chunk);
            }
        }
        joined
    }
}

/// A query ready to match symbols, one at a time.
#[derive(Debug)]
pub struct Matcher {
    /// The parts, each of which must match.
    parts: Vec<Part>,
    /// The text of the symbol being matched, kept between symbols.
    joined: String,
}

impl Matcher {
    /// The matcher of `query` by `matching`.
    #[must_use]
    pub fn new(matching: Matching, query: &str) -> Self {
        let parts = match matching {
            Matching::CaseSensitive => vec![Part::Exact(Text {
                text: query.to_owned(),
                lower: false,
            })],
            Matching::CaseInsensitive => vec![Part::Exact(Text {
                text: lower_str(query),
                lower: true,
            })],
            Matching::Fuzzy | Matching::FastFuzzy => {
                let fuzzy = matching == Matching::Fuzzy;
                query
                    .split_whitespace()
                    .map(|field| parsed(field, fuzzy))
                    .collect()
            }
        };
        Self {
            parts,
            joined: String::new(),
        }
    }

    /// Where the match of the text that `chunks` spell starts, or -1,
    /// and its score, 0 for none: gopls's `matcherFunc`. With several
    /// fields the start is the least of theirs and of 0, and the score
    /// their product.
    pub fn score(&mut self, chunks: &[&str]) -> (i64, f64) {
        let Self { parts, joined } = self;
        match parts.as_mut_slice() {
            [] => (-1, 0.0),
            [part] => part.score(chunks, joined),
            parts => parts.iter_mut().fold((0, 1.0), |(first, score), part| {
                let (at, found) = part.score(chunks, joined);
                (first.min(at), score * found)
            }),
        }
    }
}

/// The part that matches the query field `field`.
fn parsed(field: &str, fuzzy: bool) -> Part {
    if let Some(prefix) = field.strip_prefix('^') {
        return Part::Prefix(Text::smart(prefix));
    }
    if let Some(exact) = field.strip_prefix('\'') {
        return Part::Exact(Text::smart(exact));
    }
    if let Some(suffix) = field.strip_suffix('$') {
        return Part::Suffix(Text::smart(suffix));
    }
    if fuzzy {
        Part::Fuzzy(gofuzzy::Matcher::new(field))
    } else {
        Part::Fast(SymbolMatcher::new(field))
    }
}

impl Part {
    /// The start and score of the match of this part in the text that
    /// `chunks` spell, with `joined` to keep that text in.
    fn score(&mut self, chunks: &[&str], joined: &mut String) -> (i64, f64) {
        match self {
            Self::Fuzzy(matcher) => {
                let score = f64::from(matcher.score_chunks(chunks));
                let first = matcher.matched_ranges().first().copied();
                (first.map_or(-1, offset), score)
            }
            Self::Fast(matcher) => matcher
                .score_chunks(chunks)
                .map_or((-1, 0.0), |(at, score)| (offset(at), score)),
            Self::Prefix(text) => {
                let joined = text.join(chunks, joined);
                found(joined.starts_with(&text.text).then_some(0))
            }
            Self::Exact(text) => {
                let joined = text.join(chunks, joined);
                found(joined.rfind(&text.text))
            }
            Self::Suffix(text) => {
                let joined = text.join(chunks, joined);
                let at = joined.len().checked_sub(text.text.len());
                found(at.filter(|_| joined.ends_with(&text.text)))
            }
        }
    }
}

/// An offset as Go's `int`.
fn offset(at: usize) -> i64 {
    i64::try_from(at).unwrap_or(i64::MAX)
}

/// A match at `at` with the score 1, or none.
fn found(at: Option<usize>) -> (i64, f64) {
    at.map_or((-1, 0.0), |at| (offset(at), 1.0))
}
