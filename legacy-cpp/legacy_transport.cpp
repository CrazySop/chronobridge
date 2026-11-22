#include "legacy_transport.h"
#include <string.h>

static int parse_u64_digits(const uint8_t* p, const uint8_t* end, const uint8_t** next, uint64_t* val) {
    if (p >= end || *p < '0' || *p > '9') {
        return -1;
    }
    uint64_t acc = 0;
    while (p < end && *p >= '0' && *p <= '9') {
        uint64_t digit = (uint64_t)(*p - '0');
        if (acc > (UINT64_MAX - digit) / 10ULL) {
            return -2; /* overflow */
        }
        acc = acc * 10ULL + digit;
        p++;
    }
    *next = p;
    *val = acc;
    return 0;
}

extern "C" int32_t legacy_parse_range(const uint8_t* buf, size_t len, uint64_t total_size, RawRangeSlice* out) {
    if (!buf || !out || total_size == 0) {
        return -1;
    }
    out->start = 0;
    out->end = 0;
    out->content_len = 0;

    const char prefix[] = "bytes=";
    if (len <= 6 || memcmp(buf, prefix, 6) != 0) {
        return -2;
    }

    const uint8_t* cur = buf + 6;
    const uint8_t* end_ptr = buf + len;
    const uint8_t* after_start = nullptr;
    uint64_t start_val = 0;
    if (parse_u64_digits(cur, end_ptr, &after_start, &start_val) != 0) {
        return -3;
    }
    if (after_start >= end_ptr || *after_start != '-') {
        return -4;
    }

    const uint8_t* after_dash = after_start + 1;
    uint64_t end_val = total_size - 1;
    if (after_dash < end_ptr) {
        const uint8_t* after_end = nullptr;
        if (parse_u64_digits(after_dash, end_ptr, &after_end, &end_val) != 0) {
            return -5;
        }
        if (after_end != end_ptr) {
            return -6;
        }
    }

    if (start_val >= total_size || start_val > end_val) {
        return -7; /* RFC 9110 unsatisfiable / inverted range */
    }
    if (end_val >= total_size) {
        end_val = total_size - 1;
    }

    out->start = start_val;
    out->end = end_val;
    out->content_len = (end_val - start_val) + 1ULL;
    return 0;
}

extern "C" int32_t legacy_decode_frame_header(const uint8_t* buf, size_t len, uint32_t* stream_id_out, uint64_t* offset_out) {
    if (!buf || !stream_id_out || !offset_out || len < sizeof(LegacyFrameHeader)) {
        return -1;
    }
    LegacyFrameHeader hdr;
    memcpy(&hdr, buf, sizeof(LegacyFrameHeader));
    if ((hdr.flags & 0x80U) == 0) {
        return -2; /* sync bit missing */
    }
    *stream_id_out = hdr.stream_id;
    *offset_out = hdr.byte_offset;
    return 0;
}
