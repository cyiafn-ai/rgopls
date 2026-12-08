//! Expected output: upstream's `Golden`, `compareGolden`, `formatTest` and
//! `checkDifferences`.

use std::borrow::Cow;

use gosyntax::literal::quote_bytes;
use txtar::{Archive, File};

use crate::archive::{Kind, Test};
use crate::run::{Mark, Run};

/// What the markers of a test made of one `@id`.
#[derive(Clone, Debug)]
struct Golden<'t> {
    id: &'t str,
    /// What the server gave for each path below the id. The path of `@id`
    /// itself is empty.
    updated: Vec<Made>,
}

/// What the server gave for one path below an `@id`.
#[derive(Clone, Debug)]
struct Made {
    path: String,
    data: Vec<u8>,
}

/// The expected output that the markers of a test have named.
#[derive(Clone, Debug, Default)]
pub struct Goldens<'t> {
    named: Vec<Golden<'t>>,
}

impl<'t> Goldens<'t> {
    /// Notes that a marker names `id`.
    pub fn name(&mut self, id: &'t str) {
        if self.named.iter().all(|golden| golden.id != id) {
            let updated = Vec::new();
            self.named.push(Golden { id, updated });
        }
    }

    /// Notes that the server gave `got` for `@id/path`. The result says
    /// whether that agrees with what it gave for the same name before.
    pub fn update(&mut self, id: &str, path: &str, got: &[u8]) -> bool {
        let Some(golden) = self.named.iter_mut().find(|golden| golden.id == id) else {
            return true;
        };
        let known = golden.updated.iter_mut().find(|made| made.path == path);
        let Some(Made { data: earlier, .. }) = known else {
            golden.updated.push(Made {
                path: path.to_owned(),
                data: got.to_vec(),
            });
            return true;
        };
        let agrees = earlier == got;
        got.clone_into(earlier);
        agrees
    }

    /// What the server gave for the archive file `name`, if a marker
    /// asked for it.
    fn made(&self, name: &str) -> Option<&[u8]> {
        let made = self.named.iter().find_map(|golden| {
            let made = golden.updated.iter();
            made.into_iter()
                .find(|made| join(golden.id, &made.path) == name)
        });
        made.map(|made| &*made.data)
    }

    /// The archive as the run would write it: the files of the test, and
    /// of the expected output only what a marker used, with the content
    /// the server gave. Output the archive does not have is not added: a
    /// marker that names it fails, and then nothing is compared.
    fn formatted<'a>(&'a self, test: &'a Test<'a>) -> Archive<'a> {
        let mut files: Vec<File<'a>> = Vec::new();
        for (file, kind) in test.archive.files.iter().zip(&test.kinds) {
            if *kind != Kind::Golden {
                files.push(file.clone());
            } else if let Some(data) = self.made(&file.name) {
                files.push(File {
                    name: file.name.clone(),
                    data: Cow::Borrowed(data),
                });
            }
        }
        Archive {
            comment: test.archive.comment.clone(),
            files,
        }
    }
}

/// The name of the archive file that holds `@id/path`.
fn join(id: &str, path: &str) -> String {
    if path.is_empty() {
        format!("@{id}")
    } else {
        format!("@{id}/{path}")
    }
}

/// Text with a newline at its end, unless it is empty. A file of an
/// archive cannot end any other way.
fn with_newline(text: &[u8]) -> Cow<'_, [u8]> {
    if text.last().is_none_or(|&last| last == b'\n') {
        return Cow::Borrowed(text);
    }
    let mut text = text.to_vec();
    text.push(b'\n');
    Cow::Owned(text)
}

/// Notes that the server gave `got` for `@id/path`, and reports it when
/// that is not what it gave for the same name before. This gives the
/// expected output there, when the archive has it: upstream's
/// `Golden.Get`.
pub fn get<'t>(run: &mut Run<'t>, id: &str, path: &str, got: &[u8]) -> Option<&'t [u8]> {
    if !run.goldens.update(id, path, got) {
        // Upstream reports this one without the place of the marker.
        run.errors
            .push(format!("conflicting updates for golden data {id}/{path}:"));
    }
    run.test.golden(id, path)
}

/// Compares `got` with the expected output `@id/path`, and reports the
/// difference at `mark`.
pub fn compare(run: &mut Run<'_>, mark: &Mark<'_>, id: &str, path: &str, got: &[u8]) {
    let Some(want) = get(run, id, path, got) else {
        run.error(mark, &format!("missing golden file {}", join(id, path)));
        return;
    };
    if with_newline(got) != with_newline(want) {
        let (got, want) = (String::from_utf8_lossy(got), String::from_utf8_lossy(want));
        let name = join(id, path);
        let marker = &mark.note.name;
        run.error(
            mark,
            &format!("{marker} does not match {name}:\ngot:\n{got}\nwant:\n{want}"),
        );
    }
}

/// Checks that the archive is what the run would write: every expected
/// output was used and holds what the server gave. This returns what is
/// wrong. Expected output that is a unified diff may differ from the
/// diff the run would write, because one change has many diffs: the
/// marker has checked what it does.
pub fn unchanged(run: &Run<'_>) -> Vec<String> {
    let formatted = txtar::format(&run.goldens.formatted(run.test));
    if formatted == run.test.content {
        return Vec::new();
    }
    let formatted = txtar::parse(&formatted);
    let mut wrong = Vec::new();
    for (index, file) in run.test.archive.files.iter().enumerate() {
        let Some(made) = formatted.files.get(index) else {
            wrong.push(format!("test failed to create file {}", file.name));
            continue;
        };
        // Only expected output can differ under one name.
        let diffs =
            file.name == made.name && file.data.starts_with(b"@@") && made.data.starts_with(b"@@");
        if !diffs && file.data != made.data {
            let (on_disk, made) = (quote_bytes(&file.data), quote_bytes(&made.data));
            wrong.push(format!("{} differs, got:{on_disk} want:{made}", file.name));
        }
    }
    wrong
}
