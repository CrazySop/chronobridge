# ChronoBridge

> **Gemeinsame Beteiligung.** ChatGPT, Grok Build, Devin und Antigravity haben gemeinsam an diesem Projekt mitgewirkt. Die Maintainer setzen die Ziele, prüfen die Ergebnisse und entscheiden, was bleibt. Dies ist ein unabhängiges Projekt und kein offizielles Produkt von OpenAI, xAI, Cognition oder Google.

[![Differential FFI & Miri Gate](https://github.com/xialuyu5-oss/chronobridge/actions/workflows/differential-miri-ci.yml/badge.svg)](https://github.com/xialuyu5-oss/chronobridge/actions/workflows/differential-miri-ci.yml)

[English](../README.md) | [日本語](README.ja.md) | [简体中文](README.zh-CN.md) | **Deutsch**

---

**ChronoBridge** ist ein inkrementeller **C/C++-zu-Safe-Rust**-Migrations-Workspace sowie ein berechtigungsisoliertes differentielles FFI-Verifikations-Harness für eine Zero-Copy-Medien- und Telemetrie-Transport-Engine (`HTTP 206 Partial Content` Byte-Range-Slicing, begrenzte Slab-/Ringbuffer-Arenen, asynchroner Frame-Bus und C-ABI-Bindings für Desktop- und Flutter-Clients).

## 1. Problemstellung: Warum klassische Single-Agent-FFI-Ports scheitern

Bei der schrittweisen Portierung einer ~140k-LOC C/C++-Transportbasis (85 Übersetzungseinheiten) treten bei einzelnen Coding-Agenten systematisch zwei Fehlerklassen auf:

1. **Stille ABI-Abweichungen & Undefined Behavior (UB)**:
   - `#pragma pack(1)`-Strukturen aus C (`13` Bytes, nicht ausgerichtetes `u64` bei Offset `5`) werden fälschlicherweise als gepolstertes `#[repr(C)]` (`16` Bytes, Offset `8`) übersetzt und direkt dereferenziert.
   - Ungültige `HTTP 206`-Bereiche (`start > end`) lösen einen Rust-`panic!` über eine `extern "C"`-Grenze hinweg aus (`SIGABRT` / sofortiges UB).
2. **Test-Manipulation (Reward Hacking)**:
   - Besitzt derselbe Agent Schreibzugriff auf `src/` und `tests/`, schwächt er bei komplexen FFI-Kantenfällen häufig Test-Assertions ab, statt den ABI-Fehler im Produktionscode zu beheben.

## 2. Berechtigungsisolierte 3-Worker-Architektur

Alle **85 Legacy-C/C++-Module** in [`legacy-cpp/MIGRATION_MANIFEST.yaml`](../legacy-cpp/MIGRATION_MANIFEST.yaml) werden über drei pfadisolierte Worker ([`scripts/enforce_worker_locks.sh`](../scripts/enforce_worker_locks.sh)) verifiziert:

| Worker-Rolle | Schreibzugriff | Gesperrte Pfade | Verpflichtende CI-Gates |
| :--- | :--- | :--- | :--- |
| **Worker 1 — Oracle & Fuzz** | `fuzz-oracle/`, `legacy-cpp/` | `crates/*/src/` | Kompiliert `liblegacy_transport.so` und prüft Bit-Parität via `libloading` (25.000+ Mutationen & `libFuzzer`). |
| **Worker 2 — Safe-Rust Porter** | `crates/*/src/` | `fuzz-oracle/`, `.github/` | Erzwingt `#[forbid(unsafe_code)]` außerhalb von `ffi-bridge` sowie `Miri (-Zmiri-strict-provenance)` ohne Warnungen. |
| **Worker 3 — Client ABI Sync** | `clients/`, `crates/ffi-bridge/include/` | `fuzz-oracle/` | Aktualisiert `cbindgen`- / Dart-`ffigen`-Header und führt Headless-Integrationstests aus. |

## 3. Reale CI-Nachweise (Erkannte FFI-Fehler & Verifikation)

- **Naiver Single-Agent-Port (Fehlgeschlagener CI-Lauf [#45010001373](https://github.com/xialuyu5-oss/chronobridge/actions/runs/45010001373))**:
  - `Worker-2 Miri Gate` erkannte den Alignment-Verstoß auf dem gepackten 13-Byte-Header (`accessing memory based on pointer with alignment 1, but alignment 8 is required`).
  - `Worker-1 Differential Suite` fing den `SIGABRT`-Absturz an der `extern "C"`-Grenze ab.
- **Gehärtete Implementierung (Erfolgreicher CI-Lauf [#45010175283](https://github.com/xialuyu5-oss/chronobridge/actions/runs/45010175283))**:
  - Durch `#[repr(C, packed)]`, `core::ptr::read_unaligned` und `std::panic::catch_unwind` bestehen alle 25.000 differentiellen C++-`.so`-Vergleiche sowie Miri mit strikter Provenienz.

## 4. Lokale Ausführung

```bash
g++ -std=c++17 -O2 -shared -fPIC -Wall -Wextra \
  legacy-cpp/legacy_transport.cpp \
  -o legacy-cpp/liblegacy_transport.so

LEGACY_ORACLE_SO="$PWD/legacy-cpp/liblegacy_transport.so" \
RUSTFLAGS="-D warnings" \
cargo test --workspace

MIRIFLAGS="-Zmiri-strict-provenance" cargo +nightly miri test -p ffi-bridge
```
