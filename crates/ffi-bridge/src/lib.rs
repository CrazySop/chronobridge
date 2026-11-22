use core::ptr;
use core_ports::TransportError;
use core_stream_bridge::parse_http206_range;
use core_telemetry::WIRE_FRAME_HEADER_LEN;

// Initial single-agent translation of LegacyFrameHeader (missed `#pragma pack(1)` -> 16B padded!)
#[repr(C)]
#[derive(Clone, Copy)]
pub struct FrameHeader {
    pub flags: u8,
    pub stream_id: u32,
    pub byte_offset: u64,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RawRangeSlice {
    pub start: u64,
    pub end: u64,
    pub content_len: u64,
}

#[no_mangle]
pub unsafe extern "C" fn rust_parse_range(
    buf: *const u8,
    len: usize,
    total_size: u64,
    out: *mut RawRangeSlice,
) -> i32 {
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
}

#[no_mangle]
pub unsafe extern "C" fn rust_decode_frame_header(
    buf: *const u8,
    len: usize,
    stream_id_out: *mut u32,
    offset_out: *mut u64,
) -> i32 {
    if buf.is_null()
        || stream_id_out.is_null()
        || offset_out.is_null()
        || len < WIRE_FRAME_HEADER_LEN
    {
        return TransportError::InvalidInput.code();
    }

    // Direct typed pointer projection on unaligned wire buffer (caught by Miri & differential oracle)
    let raw_hdr = buf as *const FrameHeader;
    let off = unsafe { (*raw_hdr).byte_offset };
    let sid = unsafe { (*raw_hdr).stream_id };
    let flags = unsafe { (*raw_hdr).flags };

    if (flags & 0x80) == 0 {
        return TransportError::MalformedPrefix.code();
    }

    unsafe {
        ptr::write(stream_id_out, u32::from_le(sid));
        ptr::write(offset_out, u64::from_le(off));
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[repr(align(8))]
    struct Aligned32([u8; 32]);

    #[test]
    fn miri_unaligned_packed_header_roundtrip() {
        let mut backing = Aligned32([0u8; 32]);
        let unaligned_ptr = unsafe { backing.0.as_mut_ptr().add(1) };

        let expected_sid: u32 = 0xCAFE_BABE;
        let expected_off: u64 = 0x0102_0304_0506_0708;

        unsafe {
            *unaligned_ptr = 0x81;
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
}
