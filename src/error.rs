/// Errors that can occur while reading or writing a `.pri` file.
#[derive(thiserror::Error, Debug)]
pub enum PriError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("ZIP container error: {0}")]
    Zip(#[from] zip::result::ZipError),

    #[error(".pri container did not have exactly one entry (found {0})")]
    UnexpectedEntryCount(usize),

    #[error("expected tag {expected:?} at offset {offset}, found {found:?}")]
    UnexpectedTag {
        offset: usize,
        expected: [u8; 4],
        found: [u8; 4],
    },

    #[error("unexpected end of data while reading {context} at offset {offset}")]
    UnexpectedEof {
        offset: usize,
        context: &'static str,
    },

    #[error("required tag {tag:?} was not found in the document")]
    TagNotFound { tag: [u8; 4] },

    #[error("cannot write this score: {0}")]
    InvalidScore(String),
}

pub type Result<T> = std::result::Result<T, PriError>;
