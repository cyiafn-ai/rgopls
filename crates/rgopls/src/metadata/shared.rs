//! What many packages of a load name, kept once: a graph holds a
//! text, the URI of a file and a module in one place however many of
//! its packages have them.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use gotypes::BuildMix;

use super::names::Uri;
use crate::load::{Loaded, Module};

/// What many packages of a load name, each kept once.
#[derive(Default)]
pub(super) struct Shared<'a> {
    texts: HashSet<Arc<str>, BuildMix>,
    /// The URI of each file, by its path in the load.
    uris: HashMap<&'a str, Uri, BuildMix>,
    /// Where a URI is written before it is kept.
    scratch: String,
    /// The module of each path, as the first package of it has it.
    modules: HashMap<&'a str, Arc<Module>, BuildMix>,
}

impl<'a> Shared<'a> {
    /// Room for the files of `loaded`.
    pub(super) fn sized(loaded: &Loaded) -> Self {
        let files = loaded
            .packages
            .iter()
            .map(|package| package.go_files.len())
            .sum();
        Self {
            uris: HashMap::with_capacity_and_hasher(files, BuildMix::default()),
            ..Self::default()
        }
    }

    /// The one copy of `text`.
    pub(super) fn one(&mut self, text: &str) -> Arc<str> {
        if let Some(known) = self.texts.get(text) {
            return Arc::clone(known);
        }
        let new: Arc<str> = Arc::from(text);
        self.texts.insert(Arc::clone(&new));
        new
    }

    /// The URIs of the files at `paths`.
    pub(super) fn uris(&mut self, paths: &'a [String]) -> Vec<Uri> {
        let Self { uris, scratch, .. } = self;
        let listed = paths.iter().map(|path| {
            let uri = uris.entry(path).or_insert_with(|| {
                scratch.clear();
                protocol::push_uri(scratch, path);
                Uri::from(scratch.as_str())
            });
            uri.clone()
        });
        listed.collect()
    }

    /// The one copy of `module`. A module that differs from the one
    /// first met under its path is kept by itself.
    pub(super) fn module(&mut self, module: &'a Module) -> Arc<Module> {
        let known = self
            .modules
            .entry(&module.path)
            .or_insert_with(|| Arc::new(module.clone()));
        if **known == *module {
            Arc::clone(known)
        } else {
            Arc::new(module.clone())
        }
    }
}
