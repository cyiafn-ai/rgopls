//! Tests against upstream's own sandbox. `testdata/sandbox.tsv` is what
//! `fake.NewSandbox` of gopls v0.24.0 writes for small archives, and the
//! `go.sum` that `go list -mod=mod` then writes from its proxy: see the
//! crate's `CLAUDE.md`.

use std::env;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process;
use std::sync::atomic::{AtomicUsize, Ordering};

use gosyntax::literal::quote_bytes;

use crate::zip::crc32;
use crate::{Entry, Sandbox, Variable};

#[test]
fn crc32_is_the_ieee_checksum() {
    assert_eq!(
        crc32(b"123456789"),
        0xCBF4_3926,
        "the check value of CRC-32"
    );
    assert_eq!(crc32(b""), 0, "empty");
}

/// The files of a zip archive that stores them as they are, read from the
/// headers in front of each file: one line for each, sorted.
fn zip_lines(rel: &str, archive: &[u8]) -> Vec<String> {
    let number = |at: usize, len: usize| {
        let bytes = &archive[at..at + len];
        bytes
            .iter()
            .rev()
            .fold(0, |sum, &byte| sum * 256 + usize::from(byte))
    };
    let mut lines = Vec::new();
    let mut at = 0;
    while number(at, 4) == 0x0403_4b50 {
        assert_eq!(number(at + 8, 2), 0, "stored");
        let size = number(at + 18, 4);
        assert_eq!(number(at + 22, 4), size, "the size is the stored size");
        let name_at = at + 30;
        let data_at = name_at + number(at + 26, 2) + number(at + 28, 2);
        let name = String::from_utf8_lossy(&archive[name_at..name_at + number(at + 26, 2)]);
        let data = &archive[data_at..data_at + size];
        assert_eq!(
            number(at + 14, 4),
            usize::try_from(crc32(data)).unwrap(),
            "checksum"
        );
        lines.push(format!("zip {rel} {name} {}", quote_bytes(data)));
        at = data_at + size;
    }
    lines.sort();
    lines
}

/// One line for each file under `root`, as the Go program writes them.
fn tree(root: &Path) -> Vec<String> {
    let mut lines = Vec::new();
    for path in txtar::files_under(root).unwrap() {
        let rel = path
            .strip_prefix(root)
            .unwrap()
            .to_string_lossy()
            .into_owned();
        let mut data = fs::read(&path).unwrap();
        if path.extension().is_some_and(|extension| extension == "zip") {
            lines.extend(zip_lines(&rel, &data));
            continue;
        }
        if rel.ends_with("/@v/list") {
            // Upstream writes the versions in the order of a Go map, so
            // the Go program sorts them.
            let text = String::from_utf8(data).unwrap();
            let mut versions: Vec<&str> = text.lines().collect();
            versions.sort_unstable();
            data = format!("{}\n", versions.join("\n")).into_bytes();
        }
        lines.push(format!("file {rel} {}", quote_bytes(&data)));
    }
    lines
}

/// A new, empty directory for a sandbox.
pub fn scratch() -> PathBuf {
    static COUNT: AtomicUsize = AtomicUsize::new(0);
    let count = COUNT.fetch_add(1, Ordering::Relaxed);
    let root = env::temp_dir().join(format!("rgopls-fake-{}-{count}", process::id()));
    fs::create_dir_all(&root).unwrap();
    root
}

/// What a sandbox made from the archive `content` holds, and the `go.sum`
/// that `go list` writes in each directory the comment of the archive
/// names, in the notation of the Go program.
fn answer(content: &[u8]) -> String {
    let root = scratch();
    let archive = txtar::parse(content);
    let mut files = Vec::new();
    let mut proxy = Vec::new();
    for file in &archive.files {
        let data = &*file.data;
        match file.name.strip_prefix("proxy/") {
            Some(name) => proxy.push(Entry { name, data }),
            None => files.push(Entry {
                name: &file.name,
                data,
            }),
        }
    }
    let sandbox = Sandbox::new(&root, &files, &proxy).unwrap();
    let mut lines: Vec<String> = Vec::new();
    for variable in sandbox.go_env() {
        lines.push(format!("env {}={}", variable.name, variable.value));
    }
    lines.extend(tree(&root));
    let off = Variable {
        name: "GOWORK".to_owned(),
        value: "off".to_owned(),
    };
    for dir in String::from_utf8_lossy(&archive.comment).split_whitespace() {
        let output = sandbox
            .run_go(
                dir,
                &["list", "-mod=mod", "./..."],
                std::slice::from_ref(&off),
            )
            .expect("the gate needs the go command");
        assert!(
            output.status.success(),
            "go list: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let sum = fs::read(sandbox.workdir().join(dir).join("go.sum")).unwrap();
        lines.push(format!("sum {dir} {}", quote_bytes(&sum)));
    }
    assert!(
        sandbox.root().join("gopath").exists(),
        "the sandbox has a GOPATH"
    );
    sandbox.remove().unwrap();
    assert!(!root.exists(), "the sandbox is deleted");
    lines.join("\n").replace(&*root.to_string_lossy(), "$ROOT")
}

/// `GOPROXY` is a list separated by commas and bars in which a `#` is not
/// allowed, so upstream refuses a proxy in such a directory, but only when
/// the test has proxy files.
#[test]
fn a_proxy_cannot_be_in_a_directory_with_a_hash() {
    let root = env::temp_dir().join(format!("rgopls-fake-#-{}", process::id()));
    let module = Entry {
        name: "example.com/dep@v1.0.0/dep.go",
        data: b"package dep\n",
    };
    let made = |proxy: &[Entry<'_>]| {
        fs::create_dir_all(&root).unwrap();
        let sandbox = Sandbox::new(&root, &[], proxy).map(|_| ());
        fs::remove_dir_all(&root).unwrap();
        sandbox.map_err(|error| error.kind())
    };
    assert_eq!(
        made(&[module]),
        Err(ErrorKind::InvalidInput),
        "with a proxy file"
    );
    assert_eq!(made(&[]), Ok(()), "without");
}

#[test]
fn sandboxes_hold_what_upstream_writes() {
    let recorded = include_bytes!("testdata/sandbox.tsv");
    assert_eq!(recorded::compare(recorded, answer), Ok(4), "records");
}
