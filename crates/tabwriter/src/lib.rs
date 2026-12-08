//! Go's `text/tabwriter`: a filter that turns text in tab-terminated
//! cells into aligned columns.
//!
//! gofmt's layout is this algorithm: the Go printer writes cells and the
//! tab writer decides how wide each column is. So [`Writer`] follows the Go
//! package byte for byte, for every flag and every input.
//!
//! A cell ends at a tab, a vertical tab, a newline or a form feed. Cells
//! above one another in consecutive lines make a column, and a column is as
//! wide as its widest cell plus the padding. The last cell of a line is not
//! part of a column. A form feed ends a line like a newline and also ends
//! every column, and so does a line with one cell.

mod flags;
mod format;
#[cfg(test)]
mod tests;

pub use flags::Flags;
use format::{Lines, Pass, Scratch};

use gounicode::rune_count;

/// The byte that brackets text the writer must pass through unchanged:
/// Go's `tabwriter.Escape`. No UTF-8 text holds it.
pub const ESCAPE: u8 = 0xff;

/// Where a [`Writer`] sends its output. Writing cannot fail, so a caller
/// that writes to a file or a pipe collects in a `Vec` first.
pub trait Sink {
    /// Takes the next bytes of the output.
    fn put(&mut self, bytes: &[u8]);
}

impl Sink for Vec<u8> {
    fn put(&mut self, bytes: &[u8]) {
        self.extend_from_slice(bytes);
    }
}

/// How a [`Writer`] lays columns out: the arguments of Go's `NewWriter`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    /// The least width of a column, padding included.
    pub minwidth: usize,
    /// The width of a tab character, for a writer that pads with tabs.
    pub tabwidth: usize,
    /// What a column is wider than its widest cell.
    pub padding: usize,
    /// The byte that fills a cell up to the width of its column. With a
    /// tab, the columns align at multiples of `tabwidth` and a cell is
    /// left-aligned whatever the flags say.
    pub padchar: u8,
    /// The flags.
    pub flags: Flags,
}

/// One cell of a line.
#[derive(Clone, Copy, Debug, Default)]
struct Cell {
    /// How many bytes of the buffer the cell is.
    size: usize,
    /// How wide the cell is, in characters.
    width: usize,
    /// Whether a tab ends the cell. A column of empty cells that a
    /// vertical tab ends can be discarded.
    htab: bool,
}

/// The filter: Go's `tabwriter.Writer`.
///
/// Text goes in through [`Writer::write`] and comes out of the sink
/// aligned. The writer holds the text of the columns that are still open,
/// so [`Writer::flush`] must follow the last write.
#[derive(Clone, Debug)]
pub struct Writer<S> {
    output: S,
    layout: Layout,
    /// The lines that are not yet written.
    lines: Lines,
    /// Up to where in the text of the lines the width of the open cell
    /// is counted.
    pos: usize,
    /// What ends the escaped text the writer is in: [`ESCAPE`], `>` or
    /// `;` for an HTML tag or entity, or 0 outside escaped text.
    end_char: u8,
    scratch: Scratch,
}

impl<S: Sink> Writer<S> {
    /// A writer that sends its output to `output`: Go's `NewWriter`.
    #[must_use]
    pub fn new(output: S, mut layout: Layout) -> Self {
        if layout.padchar == b'\t' {
            // Tab padding cannot right-align a cell.
            layout.flags = layout.flags.without(Flags::ALIGN_RIGHT);
        }
        let lines = Lines {
            buf: Vec::new(),
            cells: Vec::new(),
            starts: vec![0],
            open: Cell::default(),
        };
        Self {
            output,
            layout,
            lines,
            pos: 0,
            end_char: 0,
            scratch: Scratch::default(),
        }
    }

    /// Takes the next bytes of the text: Go's `Writer.Write`.
    pub fn write(&mut self, buf: &[u8]) {
        let filter_html = self.layout.flags.has(Flags::FILTER_HTML);
        // Where the text that is not yet in a cell starts.
        let mut pending = 0;
        for (at, &ch) in buf.iter().enumerate() {
            let acts = if self.end_char == 0 {
                matches!(ch, b'\t' | 0x0b | b'\n' | 0x0c | ESCAPE)
                    || (filter_html && matches!(ch, b'<' | b'&'))
            } else {
                ch == self.end_char
            };
            if acts {
                self.append(buf.get(pending..at).unwrap_or_default());
                pending = at + usize::from(self.act(ch));
            }
        }
        self.append(buf.get(pending..).unwrap_or_default());
    }

    /// Writes out the columns that are still open: Go's `Writer.Flush`.
    /// Call it after the last write. The text before and after a flush
    /// shares no column, and an escape that is open ends.
    pub fn flush(&mut self) {
        if self.lines.open.size > 0 {
            // Its width and what ends it are never read: the last cell
            // of a line is in no column.
            self.terminate_cell(false);
        }
        let mut pass = Pass {
            lines: &self.lines,
            layout: self.layout,
            scratch: &mut self.scratch,
            output: &mut self.output,
        };
        pass.run();
        self.reset();
    }

    /// The sink.
    pub const fn output(&mut self) -> &mut S {
        &mut self.output
    }

    /// Ends the writer and gives the sink back. Text that was not flushed
    /// is lost.
    pub fn into_output(self) -> S {
        self.output
    }

    /// Acts on `ch`, a byte that means something where the writer is, and
    /// says whether the byte is used up. A byte that is not used up
    /// starts the text of the next cell.
    fn act(&mut self, ch: u8) -> bool {
        if self.end_char != 0 {
            let stripped = ch == ESCAPE && self.layout.flags.has(Flags::STRIP_ESCAPE);
            if !stripped {
                self.append(&[ch]);
            }
            self.end_escape();
            return true;
        }
        self.update_width();
        match ch {
            ESCAPE => {
                self.end_char = ESCAPE;
                self.layout.flags.has(Flags::STRIP_ESCAPE)
            }
            b'<' => {
                self.end_char = b'>';
                false
            }
            b'&' => {
                self.end_char = b';';
                false
            }
            _ => {
                self.end_cell(ch);
                true
            }
        }
    }

    /// Ends the open cell at `ch`: a tab, a vertical tab, a newline or a
    /// form feed.
    fn end_cell(&mut self, ch: u8) {
        let cells = self.terminate_cell(ch == b'\t');
        if ch != b'\n' && ch != 0x0c {
            return;
        }
        self.lines.starts.push(self.lines.cells.len());
        if ch == 0x0c || cells == 1 {
            // A form feed ends every column. So does a line of one cell,
            // which is in no column.
            self.flush();
            if ch == 0x0c && self.layout.flags.has(Flags::DEBUG) {
                self.output.put(b"---\n");
            }
        }
    }

    fn append(&mut self, text: &[u8]) {
        self.lines.buf.extend_from_slice(text);
        self.lines.open.size += text.len();
    }

    /// Counts the characters of the open cell that are not yet counted.
    fn update_width(&mut self) {
        let text = self.lines.buf.get(self.pos..).unwrap_or_default();
        // An escape byte is no UTF-8 and counts as one character. Text
        // between two of them is counted apart from them: text that is
        // all ASCII, as most is, is counted by its length.
        let inner = text.strip_prefix(&[ESCAPE]).unwrap_or(text);
        let inner = inner.strip_suffix(&[ESCAPE]).unwrap_or(inner);
        self.lines.open.width += rune_count(inner) + (text.len() - inner.len());
        self.pos = self.lines.buf.len();
    }

    fn end_escape(&mut self) {
        match self.end_char {
            ESCAPE => {
                self.update_width();
                if !self.layout.flags.has(Flags::STRIP_ESCAPE) {
                    // The two escape bytes are in the cell and have no
                    // width.
                    self.lines.open.width = self.lines.open.width.saturating_sub(2);
                }
            }
            // An entity is as wide as one character. A tag has no width.
            b';' => self.lines.open.width += 1,
            _ => {}
        }
        self.pos = self.lines.buf.len();
        self.end_char = 0;
    }

    /// Adds the open cell to the last line and returns how many cells
    /// the line has now.
    fn terminate_cell(&mut self, htab: bool) -> usize {
        self.lines.open.htab = htab;
        self.lines.cells.push(self.lines.open);
        self.lines.open = Cell::default();
        let start = self.lines.starts.last().copied().unwrap_or_default();
        self.lines.cells.len() - start
    }

    fn reset(&mut self) {
        self.lines.buf.clear();
        self.pos = 0;
        self.lines.open = Cell::default();
        self.end_char = 0;
        self.lines.cells.clear();
        self.lines.starts.clear();
        self.lines.starts.push(0);
    }
}
