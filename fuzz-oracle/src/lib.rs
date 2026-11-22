//! Worker 1 Ground-Truth Differential Oracle (`fuzz-oracle/`).
//! Dynamically loads compiled `liblegacy_transport.so` / `.dll` via `libloading`
//! and asserts bit-exact parity against `ffi_bridge`.
//! Worker 2 (`crates/*/src/`) is physically read/write blocked from this crate.

use ffi_bridge::RawRangeSlice;
use libloading::{Library, Symbol};
use std::path::Path;

type LegacyParseRangeFn = unsafe extern "C" fn(*const u8, usize, u64, *mut RawRangeSlice) -> i32;
type LegacyDecodeHeaderFn = unsafe extern "C" fn(*const u8, usize, *mut u32, *mut u64) -> i32;

pub struct LegacyCppOracle {
    _lib: Library,
    pub parse_range: LegacyParseRangeFn,
    pub decode_header: LegacyDecodeHeaderFn,
}

impl LegacyCppOracle {
    pub unsafe fn load<P: AsRef<Path>>(so_path: P) -> Result<Self, libloading::Error> {
        let lib = unsafe { Library::new(so_path.as_ref())? };
        let parse_sym: Symbol<LegacyParseRangeFn> = unsafe { lib.get(b"legacy_parse_range\0")? };
        let hdr_sym: Symbol<LegacyDecodeHeaderFn> =
            unsafe { lib.get(b"legacy_decode_frame_header\0")? };
        let parse_range = *parse_sym;
        let decode_header = *hdr_sym;
        Ok(Self {
            _lib: lib,
            parse_range,
            decode_header,
        })
    }

    pub fn assert_range_parity(&self, data: &[u8], total_size: u64) {
        let mut c_out = RawRangeSlice::default();
        let mut rs_out = RawRangeSlice::default();
        let c_rc = unsafe {
            (self.parse_range)(data.as_ptr(), data.len(), total_size, &mut c_out)
        };
        let rs_rc = unsafe {
            ffi_bridge::rust_parse_range(data.as_ptr(), data.len(), total_size, &mut rs_out)
        };
        assert_eq!(
            (c_rc, c_out),
            (rs_rc, rs_out),
            "differential mismatch on input={:?} total_size={}",
            data,
            total_size
        );
    }

    pub fn assert_header_parity(&self, data: &[u8]) {
        let mut c_sid = 0u32;
        let mut c_off = 0u64;
        let mut rs_sid = 0u32;
        let mut rs_off = 0u64;

        let c_rc = unsafe {
            (self.decode_header)(data.as_ptr(), data.len(), &mut c_sid, &mut c_off)
        };
        let rs_rc = unsafe {
            ffi_bridge::rust_decode_frame_header(data.as_ptr(), data.len(), &mut rs_sid, &mut rs_off)
        };
        assert_eq!(
            (c_rc, c_sid, c_off),
            (rs_rc, rs_sid, rs_off),
            "packed frame header mismatch on input={:02x?}",
            data
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn differential_corpus_when_oracle_present() {
        let Ok(so_path) = std::env::var("LEGACY_ORACLE_SO") else {
            // Skipped when C++ shared object is not pre-built (e.g. pure Miri run)
            return;
        };
        let oracle = unsafe { LegacyCppOracle::load(&so_path) }
            .expect("failed to load LEGACY_ORACLE_SO shared library");

        let range_corpus: &[(&[u8], u64)] = &[
            (b"bytes=0-499", 1000),
            (b"bytes=500-999", 1000),
            (b"bytes=500-", 1000),
            (b"bytes=0-999999", 1000),
            (b"bytes=900-100", 1000), // inverted start > end
            (b"bytes=1000-1005", 1000),
            (b"bytes=-500", 1000),
            (b"bytes=0-100extra", 1000),
            (b"bytes=1844674407370955161599-1", 1000),
            (b"", 1000),
            (b"bytes=0-0", 0),
        ];

        for &(input, total) in range_corpus {
            oracle.assert_range_parity(input, total);
        }

        // Explicit +1 byte unaligned 13-byte #pragma pack(1) header check
        #[repr(align(8))]
        struct Aligned32([u8; 32]);
        let mut aligned = Aligned32([0u8; 32]);
        aligned.0[1] = 0x81; // flags (sync bit)
        aligned.0[2..6].copy_from_slice(&0xCAFE_BABEu32.to_le_bytes());
        aligned.0[6..14].copy_from_slice(&0x0102_0304_0506_0708u64.to_le_bytes());
        oracle.assert_header_parity(&aligned.0[1..14]);

        // Deterministic PRNG differential sweep (25,000 mutated wire inputs)
        let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
        let mut scratch = [0u8; 32];
        for i in 0..25_000usize {
            let len = (i % 28) + 1;
            for b in &mut scratch[..len] {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                *b = (state & 0xFF) as u8;
            }
            // Unaligned slice (+1 offset) to catch packed vs repr(C) layout drift
            oracle.assert_header_parity(&scratch[1..len.max(1)]);
            oracle.assert_range_parity(&scratch[..len], (state % 65536) + 1);
        }
    }
}
