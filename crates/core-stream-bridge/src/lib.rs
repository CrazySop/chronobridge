#![forbid(unsafe_code)]

use core_ports::{ByteRangeSpec, TransportError};

fn parse_u64_digits(slice: &[u8]) -> Result<(u64, &[u8]), TransportError> {
    if slice.is_empty() || !slice[0].is_ascii_digit() {
        return Err(TransportError::InvalidStart);
    }
    let mut acc: u64 = 0;
    let mut idx = 0;
    while idx < slice.len() && slice[idx].is_ascii_digit() {
        let digit = (slice[idx] - b'0') as u64;
        acc = acc
            .checked_mul(10)
            .and_then(|v| v.checked_add(digit))
            .ok_or(TransportError::MalformedPrefix)?;
        idx += 1;
    }
    Ok((acc, &slice[idx..]))
}

/// Pure safe-Rust RFC 9110 HTTP 206 byte-range parser matching `legacy_parse_range` bit-for-bit.
pub fn parse_http206_range(raw: &[u8], total_size: u64) -> Result<ByteRangeSpec, TransportError> {
    if total_size == 0 {
        return Err(TransportError::InvalidInput);
    }
    if raw.len() <= 6 || &raw[..6] != b"bytes=" {
        return Err(TransportError::MalformedPrefix);
    }

    let after_prefix = &raw[6..];
    let (start_val, rest) = match parse_u64_digits(after_prefix) {
        Ok(v) => v,
        Err(TransportError::MalformedPrefix) => return Err(TransportError::InvalidStart),
        Err(e) => return Err(e),
    };

    if rest.is_empty() || rest[0] != b'-' {
        return Err(TransportError::MissingSeparator);
    }

    let after_dash = &rest[1..];
    let mut end_val = total_size - 1;
    if !after_dash.is_empty() {
        if !after_dash[0].is_ascii_digit() {
            return Err(TransportError::InvalidEnd);
        }
        let (parsed_end, trailing) = parse_u64_digits(after_dash)
            .map_err(|_| TransportError::InvalidEnd)?;
        if !trailing.is_empty() {
            return Err(TransportError::TrailingBytes);
        }
        end_val = parsed_end;
    }

    if start_val >= total_size || start_val > end_val {
        return Err(TransportError::UnsatisfiableRange);
    }
    if end_val >= total_size {
        end_val = total_size - 1;
    }

    Ok(ByteRangeSpec {
        start: start_val,
        end: end_val,
        content_len: (end_val - start_val) + 1,
    })
}
