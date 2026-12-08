//! Writing the collected lines out: Go's `Writer.format` and
//! `Writer.writeLines`.

use super::{Cell, Flags, Layout, Sink};

/// The text a writer has collected and not yet written.
#[derive(Clone, Debug)]
pub struct Lines {
    /// The text of every cell, without the bytes that end the cells.
    pub buf: Vec<u8>,
    /// The finished cells of every line.
    pub cells: Vec<Cell>,
    /// Where in `cells` each line starts. There is always a last line,
    /// which has no newline yet and which the open cell belongs to.
    pub starts: Vec<usize>,
    /// The cell that is still open.
    pub open: Cell,
}

/// What formatting needs besides the lines, kept by the writer so that a
/// flush allocates nothing: the widths of the columns being formatted,
/// and the blocks of lines that share them.
#[derive(Clone, Debug, Default)]
pub struct Scratch {
    widths: Vec<usize>,
    blocks: Vec<Block>,
}

/// One writing out of the collected lines.
pub struct Pass<'writer, S> {
    pub lines: &'writer Lines,
    pub layout: Layout,
    pub scratch: &'writer mut Scratch,
    pub output: &'writer mut S,
}

/// Consecutive lines that share the columns before one column, while
/// `format` looks for the column's cells in them.
///
/// Go's `format` calls itself once for each column. A line can have any
/// number of cells, so here the calls are these values on a stack.
#[derive(Clone, Copy, Debug)]
pub struct Block {
    /// The first line not yet written.
    line0: usize,
    /// Just after the last line.
    line1: usize,
    /// The line to look at next.
    this: usize,
}

/// A run of lines that have a cell in one column, and the column's width.
struct Column {
    width: usize,
    /// Just after the last line of the run.
    end: usize,
}

/// The longest padding written with one call.
const CHUNK: usize = 8;

impl<S: Sink> Pass<'_, S> {
    /// Writes every collected line, each cell padded to the width of its
    /// column.
    pub fn run(&mut self) {
        let mut pos = 0;
        let mut next = Some(Block {
            line0: 0,
            line1: self.lines.starts.len(),
            this: 0,
        });
        while let Some(mut block) = next {
            let column = self.scratch.widths.len();
            while block.this < block.line1 && !self.has_column(block.this, column) {
                block.this += 1;
            }
            pos = self.write_lines(pos, block.line0, block.this.min(block.line1));
            if block.this < block.line1 {
                // The lines from here that have a cell in the column
                // share its width, and are split by their next column.
                let found = self.measure(column, block);
                self.scratch.widths.push(found.width);
                self.scratch.blocks.push(block);
                next = Some(Block {
                    line0: block.this,
                    line1: found.end,
                    this: block.this,
                });
            } else {
                next = self.resume(block.line1);
            }
        }
    }

    /// The block that goes on after the lines of one of its columns are
    /// written up to `end`.
    fn resume(&mut self, end: usize) -> Option<Block> {
        let mut outer = self.scratch.blocks.pop()?;
        self.scratch.widths.pop();
        outer.line0 = end;
        // The line at `end` has no cell in the column. Going past it also
        // means that every round of `run` moves on.
        outer.this = end + 1;
        Some(outer)
    }

    /// The cells of `line` that are finished.
    fn line(&self, line: usize) -> &[Cell] {
        let Some(&start) = self.lines.starts.get(line) else {
            return &[];
        };
        let end = self.lines.starts.get(line + 1).copied();
        let end = end.unwrap_or(self.lines.cells.len());
        self.lines.cells.get(start..end).unwrap_or_default()
    }

    /// Whether `line` has a cell in `column`. Its last cell is in none.
    fn has_column(&self, line: usize, column: usize) -> bool {
        column + 1 < self.line(line).len()
    }

    /// The width of `column` over the lines of `block` from `block.this`
    /// that have a cell in it.
    fn measure(&self, column: usize, block: Block) -> Column {
        let mut width = self.layout.minwidth;
        let mut discardable = true;
        let mut end = block.this;
        while end < block.line1 && self.has_column(end, column) {
            let cell = self.line(end).get(column).copied().unwrap_or_default();
            width = width.max(cell.width + self.layout.padding);
            discardable &= cell.width == 0 && !cell.htab;
            end += 1;
        }
        if discardable && self.layout.flags.has(Flags::DISCARD_EMPTY_COLUMNS) {
            width = 0;
        }
        Column { width, end }
    }

    /// Writes the lines from `line0` to `line1`, whose text starts at
    /// `pos` in the buffer, and returns where the text after them starts.
    fn write_lines(&mut self, mut pos: usize, line0: usize, line1: usize) -> usize {
        for line in line0..line1 {
            pos = self.write_cells(pos, line);
            if line + 1 < self.lines.starts.len() {
                self.output.put(b"\n");
            }
        }
        pos
    }

    /// Writes the finished cells of `line`.
    fn write_cells(&mut self, mut pos: usize, line: usize) -> usize {
        let flags = self.layout.flags;
        // Empty cells at the start of a line are indentation.
        let mut use_tabs = flags.has(Flags::TAB_INDENT);
        for column in 0..self.line(line).len() {
            let cell = self.line(line).get(column).copied().unwrap_or_default();
            let width = self.scratch.widths.get(column).copied();
            if column > 0 && flags.has(Flags::DEBUG) {
                self.output.put(b"|");
            }
            if cell.size == 0 {
                self.pad(cell, width, use_tabs);
                continue;
            }
            use_tabs = false;
            if flags.has(Flags::ALIGN_RIGHT) {
                self.pad(cell, width, false);
                pos = self.write_text(pos, cell.size);
            } else {
                pos = self.write_text(pos, cell.size);
                self.pad(cell, width, false);
            }
        }
        pos
    }

    /// Writes `size` bytes of the buffer from `pos`.
    fn write_text(&mut self, pos: usize, size: usize) -> usize {
        let end = pos + size;
        self.output
            .put(self.lines.buf.get(pos..end).unwrap_or_default());
        end
    }

    /// Fills `cell` up to the width of its column, if it is in one.
    fn pad(&mut self, cell: Cell, column_width: Option<usize>, use_tabs: bool) {
        let Some(mut width) = column_width else {
            return;
        };
        let tabwidth = self.layout.tabwidth;
        if self.layout.padchar != b'\t' && !use_tabs {
            self.repeat(self.layout.padchar, width.saturating_sub(cell.width));
        } else if tabwidth > 0 {
            // Tabs align the column at a multiple of the tab width.
            width = width.div_ceil(tabwidth) * tabwidth;
            let missing = width.saturating_sub(cell.width);
            self.repeat(b'\t', missing.div_ceil(tabwidth));
        }
    }

    fn repeat(&mut self, byte: u8, mut count: usize) {
        let chunk = [byte; CHUNK];
        while count > CHUNK {
            self.output.put(&chunk);
            count -= CHUNK;
        }
        self.output.put(chunk.get(..count).unwrap_or_default());
    }
}
