#ifndef CHRONOBRIDGE_LEGACY_TRANSPORT_H
#define CHRONOBRIDGE_LEGACY_TRANSPORT_H

#include <stdint.h>
#include <stddef.h>

#ifdef __cplusplus
extern "C" {
#endif

#pragma pack(push, 1)
typedef struct LegacyFrameHeader {
    uint8_t  flags;        /* offset 0 (1 byte) */
    uint32_t stream_id;    /* offset 1 (4 bytes, unaligned) */
    uint64_t byte_offset;  /* offset 5 (8 bytes, unaligned; total = 13 bytes) */
} LegacyFrameHeader;
#pragma pack(pop)

typedef struct RawRangeSlice {
    uint64_t start;
    uint64_t end;
    uint64_t content_len;
} RawRangeSlice;

/* Returns 0 on valid HTTP 206 byte-range header, negative errno-style code on error */
int32_t legacy_parse_range(const uint8_t* buf, size_t len, uint64_t total_size, RawRangeSlice* out);

/* Returns 0 on valid 13-byte packed wire frame header, negative code on truncated/invalid frame */
int32_t legacy_decode_frame_header(const uint8_t* buf, size_t len, uint32_t* stream_id_out, uint64_t* offset_out);

#ifdef __cplusplus
}
#endif

#endif
