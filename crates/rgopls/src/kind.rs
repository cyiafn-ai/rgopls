//! The kinds of file gopls tells apart: its `file.Kind`.

/// What a file is to gopls. A file of no kind it knows has none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A Go source file.
    Go,
    /// A `go.mod` file.
    Mod,
    /// A `go.sum` file.
    Sum,
    /// A template.
    Tmpl,
    /// A `go.work` file.
    Work,
    /// A Go assembly file.
    Asm,
}

/// A kind of file that build constraints decide the builds of: the
/// kinds of gopls's `zeroConfigSupported`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Built {
    /// A Go source file.
    Go,
    /// A Go assembly file.
    Asm,
}

impl Kind {
    /// The kind an editor names with the language id `id` when it opens
    /// a file: gopls's `KindForLang`.
    #[must_use]
    pub fn of_language(id: &str) -> Option<Self> {
        Some(match id {
            "go" => Self::Go,
            "go.mod" => Self::Mod,
            "go.sum" => Self::Sum,
            "tmpl" | "gotmpl" => Self::Tmpl,
            "go.work" => Self::Work,
            "go.s" => Self::Asm,
            _ => return None,
        })
    }

    /// The kind the name of the file at `path` says it has: what gopls's
    /// `fileKind` makes of a file no editor named the language of. The
    /// name counts from its last dot on, as in Go's `filepath.Ext`.
    #[must_use]
    pub fn of_path(path: &str) -> Option<Self> {
        // A dot in the name of a directory gives no kind: what follows
        // it has a slash.
        let (_, extension) = path.rsplit_once('.')?;
        Some(match extension {
            "go" => Self::Go,
            "mod" => Self::Mod,
            "sum" => Self::Sum,
            "work" => Self::Work,
            "s" => Self::Asm,
            _ => return None,
        })
    }

    /// The name gopls's `Kind.String` gives `kind`, where nothing is
    /// its unknown kind.
    #[must_use]
    pub const fn name(kind: Option<Self>) -> &'static str {
        match kind {
            Some(Self::Go) => "go",
            Some(Self::Mod) => "go.mod",
            Some(Self::Sum) => "go.sum",
            Some(Self::Tmpl) => "tmpl",
            Some(Self::Work) => "go.work",
            Some(Self::Asm) => "Go assembly",
            None => "unknown FileKind(0)",
        }
    }

    /// This kind as one that has build constraints, if it is.
    #[must_use]
    pub const fn built(self) -> Option<Built> {
        match self {
            Self::Go => Some(Built::Go),
            Self::Asm => Some(Built::Asm),
            Self::Mod | Self::Sum | Self::Tmpl | Self::Work => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Built, Kind};

    #[test]
    fn a_language_id_names_a_kind() {
        let kinds = [
            "go", "go.mod", "go.sum", "tmpl", "gotmpl", "go.work", "go.s",
        ]
        .map(Kind::of_language);
        let all = [
            Kind::Go,
            Kind::Mod,
            Kind::Sum,
            Kind::Tmpl,
            Kind::Tmpl,
            Kind::Work,
            Kind::Asm,
        ];
        assert_eq!(kinds, all.map(Some));
        assert_eq!(
            ["", "Go", "plaintext", "s"].map(Kind::of_language),
            [None; 4]
        );
    }

    #[test]
    fn a_name_has_the_kind_of_what_follows_its_last_dot() {
        let kinds = [
            "/w/a.go",
            "/w/go.mod",
            "go.sum",
            "/w.go/go.work",
            "/w/x_amd64.s",
            "/w/.go",
        ];
        let all = [
            Kind::Go,
            Kind::Mod,
            Kind::Sum,
            Kind::Work,
            Kind::Asm,
            Kind::Go,
        ];
        assert_eq!(kinds.map(Kind::of_path), all.map(Some));
        let none = [
            "",
            "/w/go",
            "/w.go/x",
            "/w/a.go/",
            "/w/a.go.txt",
            "/w/a.tmpl",
            "/w/a.S",
            "/w/a.",
        ];
        assert_eq!(none.map(Kind::of_path), [None; 8]);
    }

    #[test]
    fn only_the_last_dot_of_the_name_counts() {
        let kinds = ["/w/a.b.go", "/w.d/a.go", "a.mod.s"].map(Kind::of_path);
        assert_eq!(kinds, [Kind::Go, Kind::Go, Kind::Asm].map(Some));
    }

    #[test]
    fn go_and_assembly_have_build_constraints() {
        assert_eq!(Kind::Go.built(), Some(Built::Go));
        assert_eq!(Kind::Asm.built(), Some(Built::Asm));
        assert_eq!(
            [Kind::Mod, Kind::Sum, Kind::Tmpl, Kind::Work].map(Kind::built),
            [None; 4]
        );
    }
}
