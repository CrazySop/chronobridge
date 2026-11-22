#![forbid(unsafe_code)]

use core_ports::{DecodedFrameHeader, TransportError};

pub const WIRE_FRAME_HEADER_LEN: usize = 13;

pub fn decode_packed_wire_bytes(buf: &[u8]) -> Result<DecodedFrameHeader, TransportError> {
    if buf.len() < WIRE_FRAME_HEADER_LEN {
        return Err(TransportError::InvalidInput);
    }
    let flags = buf[0];
    if (flags & 0x80) == 0 {
        return Err(TransportError::MalformedPrefix);
    }
    let stream_id = u32::from_le_bytes([buf[1], buf[2], buf[3], buf[4]]);
    let byte_offset = u64::from_le_bytes([
        buf[5], buf[6], buf[7], buf[8], buf[9], buf[10], buf[11], buf[12],
    ]);
    Ok(DecodedFrameHeader {
        flags,
        stream_id,
        byte_offset,
    })
}
