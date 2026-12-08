//! The last step of printing: Go's `trimmer`.

use tabwriter::{ESCAPE, Sink};

/// Where the trimmer is in its input.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum State {
    /// In blanks and tabs, which are held back until text follows.
    #[default]
    Space,
    /// In text between two [`ESCAPE`] bytes.
    Escape,
    Text,
}

/// Takes what the printer or the tab writer wrote and gives the final
/// text: no blanks or tabs at the end of a line, a tab for a vertical
/// tab, a line feed for a formfeed, and no [`ESCAPE`] bytes.
#[derive(Debug, Default)]
pub struct Trimmer {
    output: Vec<u8>,
    state: State,
    /// The blanks and tabs that are held back.
    space: Vec<u8>,
}

impl Trimmer {
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            output: Vec::with_capacity(capacity),
            state: State::Space,
            space: Vec::new(),
        }
    }

    /// The final text.
    pub fn finish(self) -> Vec<u8> {
        self.output
    }

    /// Takes the bytes at the start of `rest` that are outside an escape
    /// and belong together: one byte of white space, or text up to the
    /// next byte that is not text. Returns how many they are.
    fn plain(&mut self, rest: &[u8]) -> usize {
        let Some(&byte) = rest.first() else {
            return 0;
        };
        match byte {
            b'\t' | b' ' | 0x0b => {
                self.state = State::Space;
                self.space.push(if byte == 0x0b { b'\t' } else { byte });
            }
            b'\n' | 0x0c => {
                self.state = State::Space;
                self.space.clear();
                self.output.push(b'\n');
            }
            ESCAPE => {
                self.output.append(&mut self.space);
                self.state = State::Escape;
            }
            _ => {
                let end = rest.iter().position(|&byte| !is_text(byte));
                let text = rest.get(..end.unwrap_or(rest.len())).unwrap_or_default();
                self.output.append(&mut self.space);
                self.state = State::Text;
                self.output.extend_from_slice(text);
                return text.len();
            }
        }
        1
    }
}

/// Whether the trimmer passes `byte` on as it is when it is outside an
/// escape.
const fn is_text(byte: u8) -> bool {
    !matches!(byte, b'\t' | b' ' | 0x0b | b'\n' | 0x0c | ESCAPE)
}

impl Sink for Trimmer {
    fn put(&mut self, bytes: &[u8]) {
        let mut rest = bytes;
        while !rest.is_empty() {
            let taken = if self.state == State::Escape {
                // Up to the closing escape, or to the end of this write.
                let end = rest.iter().position(|&byte| byte == ESCAPE);
                let inside = rest.get(..end.unwrap_or(rest.len())).unwrap_or_default();
                self.output.extend_from_slice(inside);
                self.state = State::Space;
                self.space.clear();
                inside.len() + 1
            } else {
                self.plain(rest)
            };
            rest = rest.get(taken..).unwrap_or_default();
        }
        if self.state != State::Space {
            // Go's trimmer forgets at the end of a write that it is in
            // text. The tab writer writes whole cells, so no text goes
            // on in the next write.
            self.state = State::Space;
            self.space.clear();
        }
    }
}
