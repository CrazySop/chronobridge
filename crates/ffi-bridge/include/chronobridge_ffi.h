#ifndef CHRONOBRIDGE_FFI_H
#define CHRONOBRIDGE_FFI_H

#include <stdint.h>
#include <stddef.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct RawRangeSlice {
    uint64_t start;
    uint64_t end;
    uint64_t content_len;
} RawRangeSlice;

int32_t rust_parse_range(
    const uint8_t* buf,
    size_t len,
    uint64_t total_size,
    RawRangeSlice* out
);

int32_t rust_decode_frame_header(
    const uint8_t* buf,
    size_t len,
    uint32_t* stream_id_out,
    uint64_t* offset_out
);

#ifdef __cplusplus
}
#endif

#endif
