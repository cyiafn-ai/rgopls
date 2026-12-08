//! Which system and processor a file is for: gopls's `port`, its
//! `buildConstraintFile`, and the build that gopls judges with.

use std::borrow::Cow;
use std::env::consts::{ARCH, OS};
use std::env::var;

use gobuild::Context;

use super::table::{HOSTS, RELEASE};
use crate::kind::Built;
use crate::platform;

/// A system and a processor that Go runs on, and what a program built
/// for them has in the `Default` of its `go/build`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Host {
    /// The system, a `GOOS`.
    pub goos: &'static str,
    /// The processor, a `GOARCH`.
    pub goarch: &'static str,
    /// Whether cgo works there.
    pub cgo: bool,
    /// The tool tags: the experiments that are on and the level of the
    /// processor, with nothing in the environment that sets them.
    pub tool_tags: &'static [&'static str],
}

impl Host {
    /// A system and a processor with what a program built for them
    /// has. The table is written with this.
    #[must_use]
    pub const fn new(
        goos: &'static str,
        goarch: &'static str,
        cgo: bool,
        tool_tags: &'static [&'static str],
    ) -> Self {
        Self {
            goos,
            goarch,
            cgo,
            tool_tags,
        }
    }
}

/// What gopls judges build constraints with whatever the port: the
/// `Default` of `go/build` in its process.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Build {
    /// The build, for no port yet.
    context: Context,
}

impl Build {
    /// The build of a gopls that runs on `host`, a system and a
    /// processor by Go's names, with `variables` giving the value of
    /// `GOOS`, `GOARCH` and `CGO_ENABLED` in its environment: Go's
    /// `defaultContext`.
    ///
    /// Tool tags are those of the system and processor the environment
    /// names, and of the host if it names none. cgo is on or off as
    /// `CGO_ENABLED` says with `1` or `0`, and is otherwise on where
    /// the environment names the host and cgo works there.
    pub fn of<F>(host: (&str, &str), variables: F) -> Self
    where
        F: Fn(&str) -> Option<String>,
    {
        let set = |name: &str| variables(name).filter(|value| !value.is_empty());
        let goos = set("GOOS").unwrap_or_else(|| host.0.to_owned());
        let goarch = set("GOARCH").unwrap_or_else(|| host.1.to_owned());
        let known = HOSTS
            .iter()
            .find(|known| known.goos == goos && known.goarch == goarch);
        let cgo_enabled = match set("CGO_ENABLED").as_deref() {
            Some("1") => true,
            Some("0") => false,
            _ => (goos.as_str(), goarch.as_str()) == host && known.is_some_and(|known| known.cgo),
        };
        let tool_tags = known.map_or(&[][..], |known| known.tool_tags);
        Self {
            context: Context {
                goos: goos.into(),
                goarch: goarch.into(),
                compiler: "gc".into(),
                cgo_enabled,
                release: RELEASE,
                build_tags: Vec::new(),
                tool_tags: tool_tags.iter().map(|&tag| tag.into()).collect(),
            },
        }
    }

    /// The build of this process.
    #[must_use]
    pub fn here() -> Self {
        Self::of((platform::goos(OS), platform::goarch(ARCH)), |name| {
            var(name).ok()
        })
    }

    /// Reads a file for its ports: `path` is where it is and `content`
    /// what [`constraint_file`] keeps of it.
    #[must_use]
    pub fn judge<'a>(&'a self, path: &str, content: &'a [u8]) -> Judge<'a> {
        let path = gopath::clean(path);
        Judge {
            context: Cow::Borrowed(&self.context),
            name: path.rsplit('/').next().unwrap_or_default().into(),
            rooted: gopath::is_abs(&path),
            content,
        }
    }
}

/// A file being judged for one port after another.
#[derive(Debug)]
pub struct Judge<'a> {
    /// The build, for the port asked about last. It is that of the
    /// process until another port is asked about: most files are only
    /// judged for the port gopls itself runs on.
    context: Cow<'a, Context>,
    /// The name of the file.
    name: Box<str>,
    /// Whether the path of the file starts at the root. gopls answers
    /// no for a file whose path does not.
    rooted: bool,
    /// What is kept of the file.
    content: &'a [u8],
}

impl Judge<'_> {
    /// Whether the file is part of a build for the system `goos` and
    /// the processor `goarch`: gopls's `port.matches`. A file that Go
    /// cannot judge is for no port.
    pub fn is_for(&mut self, goos: &str, goarch: &str) -> bool {
        if !self.rooted {
            return false;
        }
        if *self.context.goos != *goos {
            self.context.to_mut().goos = goos.into();
        }
        if *self.context.goarch != *goarch {
            self.context.to_mut().goarch = goarch.into();
        }
        let open = || Ok::<_, Box<str>>(self.content);
        self.context.match_file(&self.name, open) == Ok(true)
    }
}

/// What gopls keeps of the text `content` of a file to judge its build
/// constraints: its `buildConstraintFile`.
///
/// It is the `//go:build` line or else the `// +build` lines that
/// count, and for a Go file a package clause after them. A file with
/// two `//go:build` lines keeps nothing, not even the clause.
///
/// gopls reads a file again for every port, and two texts that keep the
/// same are for the same ports.
#[must_use]
pub fn constraint_file(kind: Built, content: &[u8]) -> Vec<u8> {
    let Ok(leading) = gobuild::leading(content) else {
        return Vec::new();
    };
    let mut kept = Vec::new();
    let mut keep = |line: &[u8]| {
        kept.extend_from_slice(line);
        kept.push(b'\n');
    };
    match leading.go_build {
        Some(line) => keep(line),
        None => leading.plus_build().for_each(keep),
    }
    match kind {
        // Old constraint lines count only before a blank line.
        Built::Go => kept.extend_from_slice(b"\npackage p"),
        Built::Asm if !kept.is_empty() && leading.go_build.is_none() => kept.push(b'\n'),
        Built::Asm => {}
    }
    kept
}
