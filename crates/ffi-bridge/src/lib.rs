use core::ptr;
use core_ports::TransportError;
use core_stream_bridge::parse_http206_range;
use core_telemetry::WIRE_FRAME_HEADER_LEN;
use std::panic::{catch_unwind, AssertUnwindSafe};

#[repr(C, packed)]
#[derive(Clone, Copy)]
pub struct PackedFrameHeader {
    pub flags: u8,       // offset 0
    pub stream_id: u32,  // offset 1 (unaligned)
    pub byte_offset: u64,// offset 5 (unaligned, total = 13 bytes)
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RawRangeSlice {
    pub start: u64,
    pub end: u64,
    pub content_len: u64,
}

/// Hardened C-ABI HTTP 206 byte-range parser.
/// Never unwinds across `extern "C"`; matches `legacy_parse_range` across arbitrary fuzz inputs.
#[no_mangle]
pub unsafe extern "C" fn rust_parse_range(
    buf: *const u8,
    len: usize,
    total_size: u64,
    out: *mut RawRangeSlice,
) -> i32 {
    let res = catch_unwind(AssertUnwindSafe(|| {
        if buf.is_null() || out.is_null() || total_size == 0 {
            return TransportError::InvalidInput.code();
        }
        unsafe {
            ptr::write(out, RawRangeSlice::default());
        }
        let slice = unsafe { core::slice::from_raw_parts(buf, len) };
        match parse_http206_range(slice, total_size) {
            Ok(spec) => {
                unsafe {
                    ptr::write(
                        out,
                        RawRangeSlice {
                            start: spec.start,
                            end: spec.end,
                            content_len: spec.content_len,
                        },
                    );
                }
                0
            }
            Err(err) => err.code(),
        }
    }));

    res.unwrap_or(TransportError::InvalidInput.code())
}

/// Hardened C-ABI 13-byte `#pragma pack(1)` frame header decoder.
/// Uses `ptr::read_unaligned` to satisfy Miri `-Zmiri-strict-provenance` on arbitrary wire offsets.
#[no_mangle]
pub unsafe extern "C" fn rust_decode_frame_header(
    buf: *const u8,
    len: usize,
    stream_id_out: *mut u32,
    offset_out: *mut u64,
) -> i32 {
    let res = catch_unwind(AssertUnwindSafe(|| {
        if buf.is_null()
            || stream_id_out.is_null()
            || offset_out.is_null()
            || len < WIRE_FRAME_HEADER_LEN
        {
            return TransportError::InvalidInput.code();
        }

        let hdr = unsafe { ptr::read_unaligned(buf as *const PackedFrameHeader) };
        if (hdr.flags & 0x80) == 0 {
            return TransportError::MalformedPrefix.code();
        }

        let sid = u32::from_le(hdr.stream_id);
        let off = u64::from_le(hdr.byte_offset);
        unsafe {
            ptr::write(stream_id_out, sid);
            ptr::write(offset_out, off);
        }
        0
    }));

    res.unwrap_or(TransportError::InvalidInput.code())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[repr(align(8))]
    struct Aligned32([u8; 32]);

    #[test]
    fn miri_unaligned_packed_header_roundtrip() {
        assert_eq!(core::mem::size_of::<PackedFrameHeader>(), 13);

        // Guarantee base alignment = 8, then shift +1 so wire pointer alignment = 1
        let mut backing = Aligned32([0u8; 32]);
        let unaligned_ptr = unsafe { backing.0.as_mut_ptr().add(1) };

        let expected_sid: u32 = 0xCAFE_BABE;
        let expected_off: u64 = 0x0102_0304_0506_0708;

        unsafe {
            *unaligned_ptr = 0x81; // sync bit set
            ptr::copy_nonoverlapping(expected_sid.to_le_bytes().as_ptr(), unaligned_ptr.add(1), 4);
            ptr::copy_nonoverlapping(expected_off.to_le_bytes().as_ptr(), unaligned_ptr.add(5), 8);
        }

        let mut sid_out = 0u32;
        let mut off_out = 0u64;
        let rc = unsafe {
            rust_decode_frame_header(unaligned_ptr, 13, &mut sid_out, &mut off_out)
        };
        assert_eq!(rc, 0);
        assert_eq!(sid_out, expected_sid);
        assert_eq!(off_out, expected_off);
    }

    #[test]
    fn inverted_http206_range_never_unwinds_extern_c() {
        let malformed = b"bytes=900-100";
        let mut out = RawRangeSlice::default();
        let rc = unsafe {
            rust_parse_range(malformed.as_ptr(), malformed.len(), 1024, &mut out)
        };
        assert_eq!(rc, -7);
        assert_eq!(out, RawRangeSlice::default());
    }
}
