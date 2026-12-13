//! What gopls tells of a selection and the text an editor shows for
//! it: gopls's `hoverResult` and `formatHover`, as far as they are
//! built.

/// What gopls tells of a selection: its `hoverResult`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Told {
    /// What the selection is, as Go source text.
    pub signature: String,
    /// The same on one line.
    pub single_line: String,
    /// The first sentence of the documentation.
    pub synopsis: String,
    /// The documentation, as a doc comment.
    pub documentation: String,
    /// The name a link to the documentation shows.
    pub symbol_name: String,
    /// The path of the documentation on the site of the setting
    /// `linkTarget`, and nothing where there is no link.
    pub link_path: String,
    /// The part of that page the link goes to.
    pub link_anchor: String,
}

/// How much of what is told an editor asks for: gopls's `HoverKind`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Detail {
    /// One line.
    SingleLine,
    /// The signature alone.
    NoDocumentation,
    /// Everything, as JSON.
    Structured,
    /// The signature and the first sentence of the documentation.
    Synopsis,
    /// The signature and the documentation.
    Full,
}

impl Detail {
    /// The detail that the setting `hoverKind` names by `word`.
    #[must_use]
    pub fn named(word: &str) -> Self {
        match word {
            "SingleLine" => Self::SingleLine,
            "NoDocumentation" => Self::NoDocumentation,
            "Structured" => Self::Structured,
            "SynopsisDocumentation" => Self::Synopsis,
            _ => Self::Full,
        }
    }
}

/// The format of the text: the first that the editor named.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// `markdown`.
    Markdown,
    /// `plaintext`.
    PlainText,
    /// A name gopls knows no format by.
    Other,
}

impl Format {
    /// The format the editor names `kind`.
    #[must_use]
    pub fn named(kind: &str) -> Self {
        match kind {
            "markdown" => Self::Markdown,
            "plaintext" => Self::PlainText,
            _ => Self::Other,
        }
    }
}

/// How the text of a hover is written.
#[derive(Clone, Copy, Debug)]
pub struct Form<'a> {
    /// How much is shown.
    pub detail: Detail,
    /// The format.
    pub format: Format,
    /// The setting `linkTarget`: the site that links lead to.
    pub link_target: &'a str,
    /// Whether the setting `linksInHover` lets a hover end with a link
    /// to the documentation.
    pub linked: bool,
}

impl Told {
    /// Everything that is told, as the JSON of gopls's `hoverResult`.
    fn structured(&self) -> String {
        let members = [
            ("{\"synopsis\":", self.synopsis.as_str()),
            (",\"fullDocumentation\":", &self.documentation),
            (",\"signature\":", &self.signature),
            (",\"singleLine\":", &self.single_line),
            (",\"symbolName\":", &self.symbol_name),
            (",\"linkPath\":", &self.link_path),
            (",\"linkAnchor\":", &self.link_anchor),
        ];
        let mut out = String::new();
        for (name, value) in members {
            out.push_str(name);
            json::write_str(&mut out, value);
        }
        out.push('}');
        out
    }

    /// The link to the documentation, as gopls's `formatLink` writes
    /// it for a site.
    fn link(&self, form: Form<'_>) -> String {
        if !form.linked || self.link_path.is_empty() || form.link_target.is_empty() {
            return String::new();
        }
        let mut url = format!("https://{}/{}", form.link_target, self.link_path);
        if !self.link_anchor.is_empty() {
            url.push('#');
            url.push_str(&self.link_anchor);
        }
        match form.format {
            Format::Markdown => {
                let (name, target) = (&self.symbol_name, form.link_target);
                format!("[`{name}` on {target}]({url})")
            }
            Format::PlainText => String::new(),
            Format::Other => url,
        }
    }

    /// The text an editor shows, written in `form`: gopls's
    /// `formatHover`.
    #[must_use]
    pub fn text(&self, form: Form<'_>) -> String {
        let markdown = form.format == Format::Markdown;
        // gopls leaves an empty signature bare and takes the line
        // feeds off the ends of any other.
        let signature = if markdown && !self.signature.is_empty() {
            let trimmed = self.signature.trim_matches('\n');
            format!("```go\n{trimmed}\n```")
        } else {
            self.signature.clone()
        };
        let doc = match form.detail {
            Detail::SingleLine => return self.single_line.clone(),
            Detail::Structured => return self.structured(),
            Detail::NoDocumentation => return signature,
            Detail::Synopsis => &self.synopsis,
            Detail::Full => &self.documentation,
        };
        let doc = if markdown {
            let target = form.link_target.as_bytes();
            let written = doccomment::parse(doc.as_bytes()).markdown(target);
            String::from_utf8_lossy(&written).into_owned()
        } else {
            doc.clone()
        };
        // The sections of gopls's `formatHover` that a hover of a variable
        // fills, each with one part; a rule sets a section off in Markdown.
        let between = if markdown { "\n\n---\n\n" } else { "\n" };
        let link = self.link(form);
        let mut out = String::new();
        for part in [&signature, &doc, &link] {
            if part.is_empty() {
                continue;
            }
            if !out.is_empty() {
                out.push_str(between);
            }
            out.push_str(part);
        }
        out
    }
}
