//! The way from a type to a field or a method of it.

/// How many indices a path holds without memory of its own.
const SHORT: usize = 5;

/// The indices of the embedded fields on the way from a type to a
/// field or a method, and the index of that one at the end: Go's
/// `index` of a selection.
///
/// It is 24 bytes, and only a path of more than five indices has
/// memory of its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Path(Kept);

#[derive(Clone, Debug, PartialEq, Eq)]
enum Kept {
    /// The first `len` of `at`. The others are 0.
    Short {
        len: u8,
        at: [u32; SHORT],
    },
    Long(Box<[u32]>),
}

impl Path {
    /// A path of `len` indices that `fill` writes.
    pub fn filled<F: FnOnce(&mut [u32])>(len: usize, fill: F) -> Self {
        let mut at = [0; SHORT];
        if let (Ok(len), Some(room)) = (u8::try_from(len), at.get_mut(..len)) {
            fill(room);
            Self(Kept::Short { len, at })
        } else {
            let mut long = vec![0; len].into_boxed_slice();
            fill(&mut long);
            Self(Kept::Long(long))
        }
    }

    /// The indices, from the type on.
    #[must_use]
    pub fn as_slice(&self) -> &[u32] {
        match &self.0 {
            Kept::Short { len, at } => at.get(..usize::from(*len)).unwrap_or(at),
            Kept::Long(long) => long,
        }
    }
}
