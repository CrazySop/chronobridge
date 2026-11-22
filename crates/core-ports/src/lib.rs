#![forbid(unsafe_code)]

use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ByteRangeSpec {
    pub start: u64,
    pub end: u64,
    pub content_len: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecodedFrameHeader {
    pub flags: u8,
    pub stream_id: u32,
    pub byte_offset: u64,
}

#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum TransportError {
    #[error("null pointer or empty resource")]
    InvalidInput = -1,
    #[error("missing bytes= prefix or sync bit")]
    MalformedPrefix = -2,
    #[error("invalid range start digits")]
    InvalidStart = -3,
    #[error("missing range separator")]
    MissingSeparator = -4,
    #[error("invalid range end digits")]
    InvalidEnd = -5,
    #[error("trailing garbage in range header")]
    TrailingBytes = -6,
    #[error("unsatisfiable or inverted byte range")]
    UnsatisfiableRange = -7,
}

impl TransportError {
    pub const fn code(self) -> i32 {
        self as i32
    }
}
