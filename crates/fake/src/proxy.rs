//! A Go module proxy in a directory: upstream's `fake.WriteProxy` and
//! `proxydir.WriteModuleVersion`.

use std::fs::{self, OpenOptions};
use std::io::{self, Write as _};
use std::path::Path;

use crate::sandbox::Entry;
use crate::zip::Writer;

/// The files of one version of a module.
struct ModuleVersion<'a> {
    module: &'a str,
    version: &'a str,
    /// Each file, named by its path inside the module.
    files: Vec<Entry<'a>>,
}

/// The parts of the name of a proxy file, `module@version/path`.
struct Name<'a> {
    module: &'a str,
    version: &'a str,
    path: &'a str,
}

/// Splits the name of a proxy file at its first `@`. A name without one is
/// a module with no version and no path, as upstream has it.
fn split(name: &str) -> Name<'_> {
    let (module, rest) = name.split_once('@').unwrap_or((name, ""));
    let (version, path) = rest.split_once('/').unwrap_or((rest, ""));
    Name {
        module,
        version,
        path,
    }
}

/// Writes a proxy that serves `files` into `dir`. Each file is named
/// `module@version/path`.
///
/// # Errors
///
/// When a file cannot be written, or the path of `dir` has a `#`, which
/// `GOPROXY` cannot hold.
pub fn write(dir: &Path, files: &[Entry<'_>]) -> io::Result<()> {
    let mut versions: Vec<ModuleVersion<'_>> = Vec::new();
    for file in files {
        let Name {
            module,
            version,
            path,
        } = split(file.name);
        let entry = Entry {
            name: path,
            data: file.data,
        };
        let known = versions
            .iter_mut()
            .find(|known| known.module == module && known.version == version);
        match known {
            Some(known) => known.files.push(entry),
            None => versions.push(ModuleVersion {
                module,
                version,
                files: vec![entry],
            }),
        }
    }
    if !versions.is_empty() && dir.to_string_lossy().contains('#') {
        let why = "the proxy directory has a '#', which GOPROXY cannot hold";
        return Err(io::Error::new(io::ErrorKind::InvalidInput, why));
    }
    versions
        .iter()
        .try_for_each(|version| write_version(dir, version))
}

/// Writes what a proxy serves for one version of a module: its line in
/// `list`, and the `.mod`, `.info` and `.zip` files.
fn write_version(root: &Path, found: &ModuleVersion<'_>) -> io::Result<()> {
    let ModuleVersion {
        module,
        version,
        files,
    } = found;
    let dir = root.join(module).join("@v");
    fs::create_dir_all(&dir)?;
    let mut list = OpenOptions::new()
        .append(true)
        .create(true)
        .open(dir.join("list"))?;
    writeln!(list, "{version}")?;

    let go_mod = files.iter().find(|file| file.name == "go.mod");
    let declared = format!("module {module}");
    let go_mod = go_mod.map_or(declared.as_bytes(), |file| file.data);
    fs::write(dir.join(format!("{version}.mod")), go_mod)?;

    let info = format!("{{\"Version\": \"{version}\", \"Time\":\"2017-12-14T13:08:43Z\"}}");
    fs::write(dir.join(format!("{version}.info")), info)?;

    let mut zip = Writer::default();
    for file in files {
        zip.add(&format!("{module}@{version}/{}", file.name), file.data)?;
    }
    fs::write(dir.join(format!("{version}.zip")), zip.finish()?)
}
