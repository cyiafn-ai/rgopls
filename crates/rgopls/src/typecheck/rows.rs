//! Where the files of a checked package lie in the store's row of
//! positions: what Go's `token.FileSet` knows of them.

/// The files of one checked package in the row of positions, in the
/// order of the package's files.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rows {
    /// Where the positions of each file start in the row.
    starts: Vec<usize>,
    /// How many bytes the text of each file has.
    sizes: Vec<usize>,
}

impl Rows {
    /// The rows of files whose texts have `sizes` bytes, the first of
    /// which stands `base` positions into the row.
    pub fn new<Sizes: IntoIterator<Item = usize>>(base: u32, sizes: Sizes) -> Self {
        let mut rows = Self::default();
        let mut end = usize::try_from(base).unwrap_or(usize::MAX);
        for size in sizes {
            rows.starts.push(end);
            rows.sizes.push(size);
            // One position lies between two files, as in Go.
            end = end.saturating_add(size).saturating_add(1);
        }
        rows
    }

    /// The file that the position at `at` of the row is in, and the
    /// offset in its text, which may be one past the end: Go's
    /// `FileSet.File`.
    #[must_use]
    pub fn locate(&self, at: usize) -> Option<(usize, usize)> {
        let file = self.starts.partition_point(|&start| start <= at);
        let file = file.checked_sub(1)?;
        let offset = at.checked_sub(*self.starts.get(file)?)?;
        (offset <= self.size(file)?).then_some((file, offset))
    }

    /// How many bytes the text of the file at `file` has.
    #[must_use]
    pub fn size(&self, file: usize) -> Option<usize> {
        self.sizes.get(file).copied()
    }

    /// Where the positions of the file at `file` start in the row.
    #[must_use]
    pub fn start(&self, file: usize) -> Option<usize> {
        self.starts.get(file).copied()
    }
}
