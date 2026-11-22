#![forbid(unsafe_code)]

use bytes::Bytes;
use core_ports::{ByteRangeSpec, TransportError};

pub struct BoundedSlabWindow {
    backing: Bytes,
    high_watermark: usize,
}

impl BoundedSlabWindow {
    pub fn new(backing: Bytes, high_watermark: usize) -> Self {
        Self {
            backing,
            high_watermark,
        }
    }

    pub fn zero_copy_slice(&self, spec: ByteRangeSpec) -> Result<Bytes, TransportError> {
        let total = self.backing.len() as u64;
        if total == 0 {
            return Err(TransportError::InvalidInput);
        }
        if spec.start >= total || spec.start > spec.end || spec.end >= total {
            return Err(TransportError::UnsatisfiableRange);
        }
        let len = (spec.end - spec.start) + 1;
        if len as usize > self.high_watermark {
            return Err(TransportError::UnsatisfiableRange);
        }
        Ok(self.backing.slice((spec.start as usize)..=(spec.end as usize)))
    }
}
