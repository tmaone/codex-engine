//! Byte offsets to `Span { start, end, line, col }` via a [`LineIndex`].

/// Line-start table for turning byte offsets into 1-based line/column pairs (columns in
/// characters from the start of the line, matching [`codex_proto::Span`]).
#[derive(Clone, Debug)]
pub struct LineIndex {
    starts: Vec<u32>,
    len: u32,
}

impl LineIndex {
    /// Build the index for `src`.
    pub fn new(src: &str) -> Self {
        let mut starts = vec![0u32];
        for (offset, byte) in src.bytes().enumerate() {
            if byte == b'\n' {
                starts.push(offset as u32 + 1);
            }
        }
        Self {
            starts,
            len: src.len() as u32,
        }
    }

    /// The 1-based `(line, col)` of a byte offset, columns counted in characters of `src`.
    pub fn line_col_in(&self, src: &str, offset: u32) -> (u32, u32) {
        let offset = offset.min(self.len);
        let line = match self.starts.binary_search(&offset) {
            Ok(index) => index,
            Err(index) => index.saturating_sub(1),
        };
        let line_start = self.starts.get(line).copied().unwrap_or(0) as usize;
        let end = (offset as usize).min(src.len());
        let col = src
            .get(line_start..end)
            .map(|slice| slice.chars().count() as u32 + 1)
            .unwrap_or(1);
        (line as u32 + 1, col)
    }
}
