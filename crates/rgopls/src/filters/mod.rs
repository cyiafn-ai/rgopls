//! The directory filters of a folder: which paths below it gopls
//! leaves out, by the setting `directoryFilters` and the place of the
//! module cache. gopls's `PathIncludeFunc` and `View.filterFunc`.

#[cfg(test)]
mod tests;

/// A piece of the pattern of a rule.
#[derive(Debug)]
enum Piece {
    /// These bytes.
    Text(String),
    /// Any bytes of one line: Go's `.*`.
    Gap,
}

/// What the paths that a rule is about look like: the regular
/// expression gopls makes of the rule.
#[derive(Debug)]
enum Pattern {
    /// Every path: the rule without a path.
    All,
    /// The text at the start of the path, or anywhere in it.
    Plain { text: String, anchored: bool },
    /// Pieces one after the other, from the start of the path or from
    /// anywhere in it. The first is a text.
    Pieces { pieces: Vec<Piece>, anchored: bool },
}

/// One of the setting's rules.
#[derive(Debug)]
struct Rule {
    /// Whether the paths it is about are kept: a rule that starts
    /// with `+`.
    include: bool,
    pattern: Pattern,
}

/// The rules of a folder in the order of the setting, of which the
/// last one that is about a path decides.
#[derive(Debug, Default)]
pub struct Filters {
    rules: Vec<Rule>,
}

/// The pattern of the rule `path`, a rule without its first byte:
/// gopls's `convertFilterToRegexp`. Each part of the path is itself,
/// a part `**` is anything, and a slash follows each. A rule that
/// starts with `**` is about that anywhere in a path.
fn pattern(path: &str) -> Pattern {
    if path.is_empty() {
        return Pattern::All;
    }
    // Go drops the `^/.*` that the pattern of such a rule starts
    // with: the slash that stays is the one after it. The rule `**`
    // alone comes to one slash, which every path starts with.
    let anchored = !path.starts_with("**/");
    let mut pieces = vec![Piece::Text("/".to_owned())];
    for (at, part) in path.split('/').enumerate() {
        if part == "**" {
            if at > 0 {
                pieces.extend([Piece::Gap, Piece::Text("/".to_owned())]);
            }
        } else if let Some(Piece::Text(text)) = pieces.last_mut() {
            text.push_str(part);
            text.push('/');
        }
    }
    match <[Piece; 1]>::try_from(pieces) {
        Ok([Piece::Text(text)]) => Pattern::Plain { text, anchored },
        Ok(one) => Pattern::Pieces {
            pieces: one.into(),
            anchored,
        },
        Err(pieces) => Pattern::Pieces { pieces, anchored },
    }
}

/// Where a match can end after the text `word`, when before it the
/// match could end at `ends`.
fn after_text(ends: &[bool], bytes: &[u8], word: &str) -> Vec<bool> {
    let mut next = vec![false; ends.len()];
    let starts = ends.iter().enumerate().filter(|&(_, &end)| end);
    for after in starts.map(|(at, _)| at + word.len()) {
        let fits = bytes.get(after - word.len()..after) == Some(word.as_bytes());
        if let Some(slot) = next.get_mut(after).filter(|_| fits) {
            *slot = true;
        }
    }
    next
}

/// Where a match can end after a gap, when before it the match could
/// end at `ends`: a gap goes on from an end until its line is over.
fn after_gap(ends: &[bool], bytes: &[u8]) -> Vec<bool> {
    let before = std::iter::once(None).chain(bytes.iter().map(Some));
    let mut open = false;
    let reached = ends.iter().zip(before).map(|(&end, before)| {
        open = end || (open && before != Some(&b'\n'));
        open
    });
    reached.collect()
}

/// Whether `pieces` are in `text` one after the other, from its start
/// or from anywhere.
fn follows(pieces: &[Piece], anchored: bool, text: &str) -> bool {
    let bytes = text.as_bytes();
    // Where what was matched so far can end: every place, or the
    // start alone.
    let mut ends = vec![!anchored; bytes.len() + 1];
    if let Some(first) = ends.first_mut() {
        *first = true;
    }
    for piece in pieces {
        ends = match piece {
            Piece::Text(word) => after_text(&ends, bytes, word),
            Piece::Gap => after_gap(&ends, bytes),
        };
    }
    ends.contains(&true)
}

impl Pattern {
    /// Whether the pattern is about `path`, a path with a slash at
    /// both ends: Go's `MatchString`.
    fn matches(&self, path: &str) -> bool {
        match self {
            Self::All => true,
            Self::Plain {
                text,
                anchored: true,
            } => path.starts_with(text.as_str()),
            Self::Plain {
                text,
                anchored: false,
            } => path.contains(text.as_str()),
            Self::Pieces { pieces, anchored } => follows(pieces, *anchored, path),
        }
    }
}

impl Filters {
    /// The filters of the setting `rules`: gopls's `PathIncludeFunc`.
    /// A rule is cleaned as a path first, with its sign, so that one
    /// which climbs out of its first part loses the sign and leaves
    /// every path out.
    #[must_use]
    pub fn new<S: AsRef<str>>(rules: &[S]) -> Self {
        let rules = rules.iter().map(|rule| {
            let rule = gopath::clean(rule.as_ref());
            let mut path = rule.chars();
            Rule {
                include: path.next() == Some('+'),
                pattern: pattern(path.as_str()),
            }
        });
        Self {
            rules: rules.collect(),
        }
    }

    /// Whether the filters keep `path`, a path below the folder, with
    /// or without a slash at its ends.
    #[must_use]
    pub fn includes(&self, path: &str) -> bool {
        // Without rules there is nothing to ask, and no path to write.
        if self.rules.is_empty() {
            return true;
        }
        let mut text = String::with_capacity(path.len() + 2);
        if !path.starts_with('/') {
            text.push('/');
        }
        text.push_str(path);
        if !text.ends_with('/') {
            text.push('/');
        }
        let last = self
            .rules
            .iter()
            .rev()
            .find(|rule| rule.pattern.matches(&text));
        last.is_none_or(|rule| rule.include)
    }
}

/// The filter of a view: the filters of its folder, and one more that
/// leaves the module cache out when its path starts with the
/// folder's. gopls's `View.filterFunc`.
#[derive(Debug)]
pub struct Folder {
    /// The path of the folder.
    dir: String,
    filters: Filters,
}

impl Folder {
    /// The filter of the folder at the path `dir`, with the setting
    /// `directoryFilters` and the module cache of its Go environment.
    #[must_use]
    pub fn new<S: AsRef<str>>(dir: &str, gomodcache: &str, rules: &[S]) -> Self {
        let mut rules: Vec<&str> = rules.iter().map(AsRef::as_ref).collect();
        // The start of the path, also where no directory ends there.
        let cache = gomodcache.strip_prefix(dir).map(|below| {
            let below = below.strip_prefix('/').unwrap_or(below);
            format!("-{below}")
        });
        rules.extend(cache.as_deref());
        Self {
            dir: dir.to_owned(),
            filters: Filters::new(&rules),
        }
    }

    /// The path of the folder.
    #[must_use]
    pub fn dir(&self) -> &str {
        &self.dir
    }

    /// Whether the view leaves out the file at `path`, a cleaned
    /// path. A file that is not below the folder is never left out.
    #[must_use]
    pub fn leaves_out(&self, path: &str) -> bool {
        if !crate::views::in_dir(&self.dir, path) {
            return false;
        }
        let below = path.strip_prefix(self.dir.as_str()).unwrap_or(path);
        !self
            .filters
            .includes(below.strip_prefix('/').unwrap_or(below))
    }
}
