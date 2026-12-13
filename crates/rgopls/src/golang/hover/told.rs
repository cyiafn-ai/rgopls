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

/// How the text of a hover is written.
#[derive(Clone, Copy, Debug)]
pub struct Form<'a> {
    /// How much is shown.
    pub detail: Detail,
    /// Whether the editor reads Markdown.
    pub markdown: bool,
    /// The setting `linkTarget`: the site that a doc link in the
    /// documentation leads to.
    pub link_target: &'a str,
}

impl Told {
    /// Everything that is told, as the JSON of gopls's `hoverResult`.
    fn structured(&self) -> String {
        let members = [
            ("{\"synopsis\":", self.synopsis.as_str()),
            (",\"fullDocumentation\":", &self.documentation),
            (",\"signature\":", &self.signature),
            (",\"singleLine\":", &self.single_line),
            (",\"symbolName\":", ""),
            (",\"linkPath\":", ""),
            (",\"linkAnchor\":", ""),
        ];
        let mut out = String::new();
        for (name, value) in members {
            out.push_str(name);
            json::write_str(&mut out, value);
        }
        out.push('}');
        out
    }

    /// The text an editor shows, written in `form`: gopls's
    /// `formatHover`.
    #[must_use]
    pub fn text(&self, form: Form<'_>) -> String {
        // gopls leaves an empty signature bare and takes the line
        // feeds off the ends of any other.
        let signature = self.signature.trim_matches('\n');
        let mut out = if form.markdown && !self.signature.is_empty() {
            format!("```go\n{signature}\n```")
        } else {
            self.signature.clone()
        };
        let doc = match form.detail {
            Detail::SingleLine => return self.single_line.clone(),
            Detail::Structured => return self.structured(),
            Detail::NoDocumentation => return out,
            Detail::Synopsis => &self.synopsis,
            Detail::Full => &self.documentation,
        };
        let doc = if form.markdown {
            let target = form.link_target.as_bytes();
            let markdown = doccomment::parse(doc.as_bytes()).markdown(target);
            String::from_utf8_lossy(&markdown).into_owned()
        } else {
            doc.clone()
        };
        if doc.is_empty() {
            return out;
        }
        // A rule sets the documentation off from what is above it.
        let between = match (form.markdown, out.is_empty()) {
            (_, true) => "",
            (true, false) => "\n\n---\n\n",
            (false, false) => "\n",
        };
        out.push_str(between);
        out.push_str(&doc);
        out
    }
}
