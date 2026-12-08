//! The directory a test runs in: upstream's `fake.Sandbox`.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use crate::proxy;

/// A file to write: its name, with `/` between the elements, and its
/// content.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry<'a> {
    /// The name.
    pub name: &'a str,
    /// The content.
    pub data: &'a [u8],
}

/// A variable of an environment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Variable {
    /// The name.
    pub name: String,
    /// The value.
    pub value: String,
}

/// What a file of the working directory writes for the path of that
/// directory.
const WORKDIR: &[u8] = b"$SANDBOX_WORKDIR";

/// A directory with the working directory of a test in `work`, a Go proxy
/// in `proxy` and a `GOPATH` in `gopath`.
#[derive(Debug)]
pub struct Sandbox {
    root: PathBuf,
    workdir: PathBuf,
}

impl Sandbox {
    /// Makes a sandbox in the directory `root`, which exists and is empty.
    /// `files` go to the working directory and `proxy_files`, each named
    /// `module@version/path`, are what the proxy serves.
    ///
    /// # Errors
    ///
    /// When a directory or a file cannot be written.
    pub fn new(root: &Path, files: &[Entry<'_>], proxy_files: &[Entry<'_>]) -> io::Result<Self> {
        let sandbox = Self {
            root: root.to_path_buf(),
            workdir: root.join("work"),
        };
        fs::create_dir_all(sandbox.gopath())?;
        let proxy = root.join("proxy");
        fs::create_dir_all(&proxy)?;
        proxy::write(&proxy, proxy_files)?;
        fs::create_dir_all(&sandbox.workdir)?;
        let workdir = sandbox.workdir.to_string_lossy();
        for file in files {
            let path = sandbox.workdir.join(file.name);
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(path, replace(file.data, WORKDIR, workdir.as_bytes()))?;
        }
        Ok(sandbox)
    }

    /// The directory of the sandbox.
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The working directory, which holds the files of the test.
    #[must_use]
    pub fn workdir(&self) -> &Path {
        &self.workdir
    }

    fn gopath(&self) -> PathBuf {
        self.root.join("gopath")
    }

    /// The Go environment of the sandbox, in the order of the names. An
    /// empty value takes a setting of the machine away.
    #[must_use]
    pub fn go_env(&self) -> Vec<Variable> {
        let gopath = self.gopath().to_string_lossy().into_owned();
        let goproxy = format!("file://{}/proxy", self.root.to_string_lossy());
        let variables = [
            ("GO111MODULE", String::new()),
            ("GOMODCACHE", String::new()),
            ("GOPACKAGESDRIVER", "off".to_owned()),
            ("GOPATH", gopath),
            ("GOPROXY", goproxy),
            ("GOSUMDB", "off".to_owned()),
            // A test must not download a toolchain.
            ("GOTOOLCHAIN", "local".to_owned()),
        ];
        let variable = |(name, value): (&str, String)| Variable {
            name: name.to_owned(),
            value,
        };
        variables.into_iter().map(variable).collect()
    }

    /// Runs `go` with `args` in the directory `dir` of the working
    /// directory. Its environment is that of this process, then the Go
    /// environment of the sandbox, then `env`.
    ///
    /// # Errors
    ///
    /// When `go` cannot be started. A command that fails is not an error:
    /// its status and what it printed are in the output.
    pub fn run_go(&self, dir: &str, args: &[&str], env: &[Variable]) -> io::Result<Output> {
        let mut command = Command::new("go");
        command.args(args).current_dir(self.workdir.join(dir));
        for variable in self.go_env().iter().chain(env) {
            command.env(&variable.name, &variable.value);
        }
        command.output()
    }

    /// Deletes the sandbox.
    ///
    /// # Errors
    ///
    /// When a file cannot be deleted.
    pub fn remove(self) -> io::Result<()> {
        // The module cache is read-only, and `go` knows how to delete it.
        if self.gopath().join("pkg").exists() {
            self.run_go("", &["clean", "-modcache"], &[])?;
        }
        fs::remove_dir_all(&self.root)
    }
}

/// `text` with `new` in the place of each `old`.
fn replace(text: &[u8], old: &[u8], new: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.windows(old.len()).position(|window| window == old) {
        let (before, after) = rest.split_at(at);
        out.extend_from_slice(before);
        out.extend_from_slice(new);
        rest = after.get(old.len()..).unwrap_or_default();
    }
    out.extend_from_slice(rest);
    out
}
