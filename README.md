# ChronoBridge — Incremental C/C++ to Safe-Rust Transport Migration & Differential FFI Harness

`chronobridge` is an incremental C/C++-to-Rust migration workspace for a zero-copy media & telemetry transport engine (`HTTP 206 Partial Content` range slicing, bounded slab/ringbuffer arenas, async frame routing bus, and C-ABI FFI bindings for desktop and Flutter clients).

## Why Permission-Isolated 3-Worker Verification?

Single-context coding agents routinely fail on C/C++-to-Rust FFI ports in two ways:
1. **Silent ABI / Undefined Behavior regressions**: e.g. translating `#pragma pack(1)` wire/IPC structs (`13` bytes, unaligned `u64` at offset `5`) into padded `#[repr(C)]` (`16` bytes, offset `8`), or allowing panics to unwind across `extern "C"` boundaries.
2. **Assertion / Test Gaming (Reward Hacking)**: weakening unit test assertions when differential edge cases fail.

To prevent both failure modes, each of the **85 legacy C/C++ translation units** (`legacy-cpp/MIGRATION_MANIFEST.yaml`) is ported through three directory-isolated workers:

| Worker | Write Scope | Read-Blocked | Verification Gate |
| :--- | :--- | :--- | :--- |
| **Worker 1 — Oracle & Fuzz Harness** | `fuzz-oracle/` | — | Compiles `legacy-cpp/*.cpp` into `liblegacy_transport.so` (`-fsanitize=address,undefined`) via `libloading` and runs differential inputs (`cargo-fuzz` / deterministic corpus) against `ffi-bridge`. |
| **Worker 2 — Safe-Rust Porter** | `crates/*/src/` | `fuzz-oracle/` (read/write locked) | `#[forbid(unsafe_code)]` in all pure crates; must pass `cargo +nightly miri test -Zmiri-strict-provenance` + bit-exact `fuzz-oracle` parity. |
| **Worker 3 — ABI & Client Parity** | `clients/`, `crates/ffi-bridge/include/` | `fuzz-oracle/` | Regenerates `cbindgen` / Dart `ffigen` bindings and runs headless HTTP 206 + FFI client integration checks. |

## Workspace Layout (9 Crates)

- `crates/core-ports` — `#[forbid(unsafe_code)]` transport traits, range descriptors, and error codes
- `crates/core-memory` — `#[forbid(unsafe_code)]` zero-allocation ring/slab frame slicing utilities
- `crates/core-bus` — `#[forbid(unsafe_code)]` bounded async `tokio` frame/telemetry dispatch bus
- `crates/core-stream-bridge` — `#[forbid(unsafe_code)]` `tokio` + `axum` `HTTP 206 Partial Content` zero-copy `Bytes` range responder
- `crates/core-telemetry` — `#[forbid(unsafe_code)]` wire header sequence & window state machine
- `crates/core-extensions` — `#[forbid(unsafe_code)]` stream filter & backpressure stages
- `crates/ffi-bridge` — Auditable `extern "C"` ABI boundary (`RawRangeSlice`, `read_unaligned` packed header decoder, unwind guard)
- `crates/desktop-runner` — Headless transport & stream benchmark runner
- `fuzz-oracle` — `libloading` C/C++ `.so` shadow-execution differential oracle & `libFuzzer` target (`fuzz/fuzz_targets/parse_range_diff.rs`)

## Quick Verification

```bash
# 1. Build legacy C++ ground-truth shared library & run differential parity tests
g++ -std=c++17 -O2 -shared -fPIC legacy-cpp/legacy_transport.cpp -o legacy-cpp/liblegacy_transport.so
cargo test --workspace

# 2. Run Miri with strict provenance across the FFI boundary
MIRIFLAGS="-Zmiri-strict-provenance" cargo +nightly miri test -p ffi-bridge
```
