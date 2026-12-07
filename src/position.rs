/// A range of text in a changelog document.
#[derive(Debug, Eq, PartialEq, Clone, Copy)]
pub struct Position {
    /// Where the range starts (inclusive).
    pub start: Point,
    /// Where the range ends (exclusive).
    pub end: Point,
}

/// A location in a changelog document.
#[derive(Debug, Eq, PartialEq, Clone, Copy)]
pub struct Point {
    /// The line number (1-indexed).
    pub line: usize,
    /// The column number (1-indexed).
    pub column: usize,
    /// The byte offset into the document (0-indexed).
    pub offset: usize,
}

impl From<markdown::unist::Position> for Position {
    fn from(value: markdown::unist::Position) -> Self {
        Self {
            start: value.start.into(),
            end: value.end.into(),
        }
    }
}

impl From<markdown::unist::Point> for Point {
    fn from(value: markdown::unist::Point) -> Self {
        Self {
            line: value.line,
            column: value.column,
            offset: value.offset,
        }
    }
}
