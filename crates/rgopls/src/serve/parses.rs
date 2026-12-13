//! The Go files the server has parsed, kept while their texts stand:
//! what gopls's `parseCache` is for.

use std::collections::HashMap;
use std::sync::Arc;

use crate::golang::File;
use crate::typecheck::Stamp;

/// How many bytes of text the kept files have together at most. The
/// file used last is kept whatever its size.
const LIMIT: usize = 4 << 20;

/// One kept file.
#[derive(Debug)]
struct Slot {
    /// Which text of the file was parsed.
    stamp: Stamp,
    file: Arc<File>,
    /// When it was last asked for, by the count of [`Parses`].
    used: u64,
}

/// The parsed files by their URIs, each in the text it had when it
/// was last parsed. The files used least recently go when the texts
/// together pass [`LIMIT`].
#[derive(Debug, Default)]
pub struct Parses {
    slots: HashMap<Box<str>, Slot>,
    /// How many times a file was asked for or kept.
    clock: u64,
    /// The bytes of the texts of the kept files.
    bytes: usize,
}

impl Parses {
    /// The parse of the file `uri` in the text `stamp`, if it is kept.
    pub fn get(&mut self, uri: &str, stamp: Stamp) -> Option<Arc<File>> {
        let slot = self.slots.get_mut(uri).filter(|slot| slot.stamp == stamp)?;
        self.clock += 1;
        slot.used = self.clock;
        Some(Arc::clone(&slot.file))
    }

    /// Keeps `file`, the parse of the file `uri` in the text `stamp`,
    /// in place of an older text of the same file.
    pub fn keep(&mut self, uri: &str, stamp: Stamp, file: &Arc<File>) {
        self.clock += 1;
        let slot = Slot {
            stamp,
            file: Arc::clone(file),
            used: self.clock,
        };
        self.bytes += file.given().len();
        if let Some(old) = self.slots.insert(uri.into(), slot) {
            self.bytes -= old.file.given().len();
        }
        while self.bytes > LIMIT && self.slots.len() > 1 {
            let oldest = self.slots.iter().min_by_key(|(_, slot)| slot.used);
            let Some(uri) = oldest.map(|(uri, _)| uri.clone()) else {
                break;
            };
            if let Some(gone) = self.slots.remove(&uri) {
                self.bytes -= gone.file.given().len();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::{LIMIT, Parses};
    use crate::golang::File;
    use crate::typecheck::Stamp;

    /// A file of `size` bytes, parsed.
    fn file(size: usize) -> Arc<File> {
        let mut text = b"package p\n".to_vec();
        text.resize(size, b'\n');
        Arc::new(File::parse(&text))
    }

    /// A parse is kept for the text it is of: asked for with the
    /// same stamp it is the same parse, and with another, as an open
    /// file has after a change and a file on disk after the server is
    /// told of one, there is none. A new text takes the place of the
    /// old one.
    #[test]
    fn a_parse_is_kept_for_one_text_of_a_file() {
        let mut parses = Parses::default();
        let (first, second) = (file(10), file(20));
        parses.keep("file:///a.go", Stamp::Open(1), &first);
        let kept = parses.get("file:///a.go", Stamp::Open(1));
        assert!(kept.is_some_and(|kept| Arc::ptr_eq(&kept, &first)));
        assert!(parses.get("file:///a.go", Stamp::Open(2)).is_none());
        assert!(parses.get("file:///a.go", Stamp::Disk(1)).is_none());
        assert!(parses.get("file:///b.go", Stamp::Open(1)).is_none());
        parses.keep("file:///a.go", Stamp::Open(2), &second);
        assert!(parses.get("file:///a.go", Stamp::Open(1)).is_none());
        let kept = parses.get("file:///a.go", Stamp::Open(2));
        assert!(kept.is_some_and(|kept| Arc::ptr_eq(&kept, &second)));
        assert_eq!((parses.slots.len(), parses.bytes), (1, 20));
    }

    /// When the texts pass the limit, the files asked for longest
    /// ago go, and as many as it takes. The file kept last stays
    /// even if it alone is over the limit.
    #[test]
    fn the_files_used_least_recently_go_first() {
        let mut parses = Parses::default();
        let third = LIMIT / 3;
        let kept = |parses: &mut Parses, uri: &str| parses.get(uri, Stamp::Disk(0)).is_some();
        for uri in ["a", "b", "c"] {
            parses.keep(uri, Stamp::Disk(0), &file(third));
        }
        assert_eq!(parses.slots.len(), 3);
        // `a` is used again, so `b` is the one used longest ago.
        assert!(kept(&mut parses, "a"));
        parses.keep("d", Stamp::Disk(0), &file(third));
        assert!(!kept(&mut parses, "b"));
        assert!(kept(&mut parses, "c") && kept(&mut parses, "d") && kept(&mut parses, "a"));
        assert_eq!(parses.bytes, 3 * third);
        // A file that needs the room of two takes it from the two
        // used longest ago.
        parses.keep("e", Stamp::Disk(0), &file(2 * third));
        assert!(!kept(&mut parses, "c") && !kept(&mut parses, "d"));
        assert!(kept(&mut parses, "a") && kept(&mut parses, "e"));
        parses.keep("f", Stamp::Disk(0), &file(LIMIT + 1));
        assert!(kept(&mut parses, "f"));
        assert_eq!((parses.slots.len(), parses.bytes), (1, LIMIT + 1));
    }
}
