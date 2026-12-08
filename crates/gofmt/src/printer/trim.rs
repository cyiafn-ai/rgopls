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

    /// Takes one byte that is not inside an escape.
    fn plain(&mut self, byte: u8) {
        match byte {
            b'\t' | b' ' => {
                self.state = State::Space;
                self.space.push(byte);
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
                self.output.append(&mut self.space);
                self.state = State::Text;
                self.output.push(byte);
            }
        }
    }
}

impl Sink for Trimmer {
    fn put(&mut self, bytes: &[u8]) {
        let mut rest = bytes;
        while let Some((&byte, after)) = rest.split_first() {
            if self.state == State::Escape {
                // Up to the closing escape, or to the end of this write.
                let end = rest.iter().position(|&byte| byte == ESCAPE);
                let inside = rest.get(..end.unwrap_or(rest.len())).unwrap_or_default();
                self.output.extend_from_slice(inside);
                self.state = State::Space;
                self.space.clear();
                rest = rest.get(inside.len() + 1..).unwrap_or_default();
                continue;
            }
            self.plain(if byte == 0x0b { b'\t' } else { byte });
            rest = after;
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
