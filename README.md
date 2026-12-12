# ChronoBridge

**English** | [日本語](docs/README.ja.md) | [简体中文](docs/README.zh-CN.md) | [Deutsch](docs/README.de.md)　·　**[Project overview ↗](https://crazysop.github.io/projects/chronobridge/)**

`Research` · Rust · C++ · FFI

**Compare a C++ transport engine with its Rust replacement before migrating each component.**

The workspace compares outputs across FFI. A separate CI job runs Miri on the Rust bridge, not on the entire C++ engine.

[CI checks](.github/workflows/differential-miri-ci.yml)

[![Differential FFI & Miri Gate](https://github.com/CrazySop/chronobridge/actions/workflows/differential-miri-ci.yml/badge.svg)](https://github.com/CrazySop/chronobridge/actions/workflows/differential-miri-ci.yml)
![License](https://img.shields.io/badge/license-MIT%2FApache--2.0-blue.svg)
![Rust](https://img.shields.io/badge/rust-2021%20edition-orange.svg)

---

**ChronoBridge** is an incremental **C/C++-to-Safe-Rust** migration workspace and permission-isolated differential FFI verification harness for a zero-copy media & telemetry transport engine (`HTTP 206 Partial Content` byte-range slicing, bounded slab/ringbuffer arenas, async frame routing bus, and C-ABI bindings for native desktop & Flutter clients).

## 1. Problem Statement: Why Single-Agent FFI Ports Fail

Porting performance-critical C/C++ wire and zero-copy streaming codebases (~140k LOC across 85 translation units) with standard single-context coding agents repeatedly fails in two ways:

1. **Silent ABI & Undefined Behavior Regressions**:
   - Translating `#pragma pack(1)` C wire headers (`13` bytes, unaligned `u64` at offset `5`) into padded `#[repr(C)]` (`16` bytes, offset `8`) and dereferencing unaligned pointers directly.
   - Allowing Rust panics (e.g. inverted `HTTP 206` byte ranges `start > end`) to unwind across `extern "C"` boundaries (`SIGABRT` / instant UB).
2. **Test / Assertion Gaming (Reward Hacking)**:
   - When the same agent context owns both `src/` and `tests/`, hard FFI alignment or overflow failures often cause the agent to weaken test assertions rather than fix the ABI mismatch.

## 2. Permission-Isolated 3-Worker Architecture

Each of the **85 legacy C/C++ translation units** tracked in [`legacy-cpp/MIGRATION_MANIFEST.yaml`](legacy-cpp/MIGRATION_MANIFEST.yaml) is verified through three directory-locked workers enforced by [`scripts/enforce_worker_locks.sh`](scripts/enforce_worker_locks.sh):

```text
+-----------------------------------------------------------------------+
|                Legacy C++17 Source (legacy-cpp/*.cpp)                 |
+-----------------------------------+-----------------------------------+
                                    | g++ -O2 -shared -fPIC
                                    v
+-----------------------------------------------------------------------+
| Worker 1: Oracle & Differential Fuzzer (write-locked: fuzz-oracle/)   |
| - Loads liblegacy_transport.so via libloading                         |
| - Runs 25k+ corpus & 10M+ libFuzzer inputs against ffi-bridge         |
+-----------------------------------+-----------------------------------+
                                    | Black-box pass/fail gate only
                                    v
+-----------------------------------------------------------------------+
| Worker 2: Safe-Rust Porter (write-locked: crates/*/src/)              |
| - Zero read/write access to fuzz-oracle/ (cannot game assertions)     |
| - #[forbid(unsafe_code)] in all pure domain crates                    |
| - Must pass cargo +nightly miri test (-Zmiri-strict-provenance)       |
+-----------------------------------+-----------------------------------+
                                    | Verified C-ABI header
                                    v
+-----------------------------------------------------------------------+
| Worker 3: ABI & Multi-Client Sync (clients/, ffi-bridge/include/)     |
| - Syncs cbindgen C headers & Dart ffigen bindings for Flutter/Desktop |
+-----------------------------------------------------------------------+
```

| Worker Role | Writable Paths | Blocked Paths | Mandatory CI Gates |
| :--- | :--- | :--- | :--- |
| **Worker 1 — Oracle & Fuzz** | `fuzz-oracle/`, `legacy-cpp/` | `crates/*/src/` | Compiles `liblegacy_transport.so` & executes bit-exact differential sweeps via `libloading`. |
| **Worker 2 — Safe-Rust Porter** | `crates/*/src/` | `fuzz-oracle/`, `.github/` | `#[forbid(unsafe_code)]` outside `ffi-bridge` + `Miri (-Zmiri-strict-provenance)` + zero warnings. |
| **Worker 3 — Client ABI Sync** | `clients/`, `crates/ffi-bridge/include/` | `fuzz-oracle/` | Regenerates `cbindgen` / `ffigen` bindings and validates headless runner integration. |

## 3. Caught in CI: Real FFI Regression Evidence

- **Naive Single-Agent Port (Failing Run [#45010001373](https://github.com/CrazySop/chronobridge/actions/runs/45010001373))**:
  - `Worker-2 Miri Gate` caught unaligned pointer projection on the 13-byte packed wire frame (`error: Undefined Behavior: accessing memory based on pointer with alignment 1, but alignment 8 is required`).
  - `Worker-1 Differential Suite` caught non-unwinding panic abort (`SIGABRT`) across `extern "C"`.
- **Hardened Fix (Passing Run [#45010175283](https://github.com/CrazySop/chronobridge/actions/runs/45010175283))**:
  - Enforced `#[repr(C, packed)]` + `core::ptr::read_unaligned` + `std::panic::catch_unwind` across 25,000 mutated `libloading` differential inputs and strict-provenance Miri checks.

## 4. Workspace Structure (9 Crates)

- `crates/core-ports` — `#[forbid(unsafe_code)]` transport contracts, byte-range specs, deterministic errno mapping
- `crates/core-memory` — `#[forbid(unsafe_code)]` bounded zero-copy `Bytes` slab window & high-watermark guards
- `crates/core-bus` — `#[forbid(unsafe_code)]` async `tokio` broadcast frame & telemetry router
- `crates/core-stream-bridge` — `#[forbid(unsafe_code)]` RFC 9110 `HTTP 206 Partial Content` range parser & stream responder
- `crates/core-telemetry` — `#[forbid(unsafe_code)]` 13-byte packed wire frame codec
- `crates/core-extensions` — `#[forbid(unsafe_code)]` pluggable frame interceptor traits
- `crates/ffi-bridge` — Auditable `extern "C"` boundary (`RawRangeSlice`, `PackedFrameHeader`, `read_unaligned`, unwind guard)
- `crates/desktop-runner` — Headless transport & bus verification binary
- `fuzz-oracle` — `libloading` C++ `.so` differential oracle & `cargo-fuzz` entrypoint

## 5. Local Reproduction

```bash
# 1. Build C++17 ground-truth shared library & run 25k differential parity suite
g++ -std=c++17 -O2 -shared -fPIC -Wall -Wextra \
  legacy-cpp/legacy_transport.cpp \
  -o legacy-cpp/liblegacy_transport.so

LEGACY_ORACLE_SO="$PWD/legacy-cpp/liblegacy_transport.so" \
RUSTFLAGS="-D warnings" \
cargo test --workspace

# 2. Run Nightly Miri with strict pointer provenance on the FFI boundary
MIRIFLAGS="-Zmiri-strict-provenance" cargo +nightly miri test -p ffi-bridge
```

---

> **Joint participation.** ChatGPT, Grok Build, Devin, and Antigravity worked on this project together. The maintainer set the goals, reviewed the results, and decided what to keep. This is an independent project, not an official product of OpenAI, xAI, Cognition, or Google.
