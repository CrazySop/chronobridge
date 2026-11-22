#![no_main]
// cargo-fuzz target executed by Worker 1 (`cargo +nightly fuzz run parse_range_diff`)
// Worker 2 (`crates/*/src/`) has zero read/write access to `fuzz-oracle/`.

use ffi_bridge::RawRangeSlice;
use fuzz_oracle::LegacyCppOracle;
use std::sync::LazyLock;

static ORACLE: LazyLock<LegacyCppOracle> = LazyLock::new(|| {
    let path = std::env::var("LEGACY_ORACLE_SO")
        .unwrap_or_else(|_| "../legacy-cpp/liblegacy_transport.so".to_string());
    unsafe { LegacyCppOracle::load(path).expect("load liblegacy_transport.so") }
});

pub fn fuzz_entry(data: &[u8]) {
    if data.len() < 2 {
        return;
    }
    let total_size = u16::from_le_bytes([data[0], data[1]]) as u64;
    let body = &data[2..];

    let mut c_out = RawRangeSlice::default();
    let mut rs_out = RawRangeSlice::default();
    let c_rc = unsafe {
        (ORACLE.parse_range)(body.as_ptr(), body.len(), total_size, &mut c_out)
    };
    let rs_rc = unsafe {
        ffi_bridge::rust_parse_range(body.as_ptr(), body.len(), total_size, &mut rs_out)
    };
    assert_eq!((c_rc, c_out), (rs_rc, rs_out));
    ORACLE.assert_header_parity(body);
}
