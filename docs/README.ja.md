# ChronoBridge（クロノブリッジ）

[English](../README.md) | **日本語** | [简体中文](README.zh-CN.md) | [Deutsch](README.de.md)　·　**[プロジェクト紹介 ↗](https://crazysop.github.io/projects/chronobridge/?lang=ja)**

`研究用` · Rust · C++ · FFI

**同じ入力で C++ と Rust の転送処理を比較し、部品ごとに移植します。**

FFI 経由で出力を比較し、CI で Rust のブリッジ部分を Miri で検査します。C++ 全体の検証ではありません。

[CI の検査内容](../.github/workflows/differential-miri-ci.yml)

[![Differential FFI & Miri Gate](https://github.com/CrazySop/chronobridge/actions/workflows/differential-miri-ci.yml/badge.svg)](https://github.com/CrazySop/chronobridge/actions/workflows/differential-miri-ci.yml)

---

**ChronoBridge** は、ゼロコピー・メディア／テレメトリ転送エンジン（`HTTP 206 Partial Content` レンジスライス、境界付き Slab/RingBuffer アリーナ、非同期フレームバス、およびデスクトップ／Flutter クライアント向け C-ABI バインディング）を対象とした、**レガシー C/C++ から Safe Rust への段階的移行ワークスペースおよび権限分離型差分 FFI 検証ハーネス**です。

## 1. 背景と課題：なぜ単一 AI エージェントによる FFI 移植は破綻するのか

約 14 万行（85 翻訳単位）規模の C/C++ 通信・ストリーミング基盤を単一コンテキストのコーディングエージェントで Rust へ移植すると、主に以下の 2 つの致命的な問題が発生します。

1. **サイレントな ABI 不整合と未定義動作（Undefined Behavior）の混入**：
   - `#pragma pack(1)` が指定された 13 バイトの C 構造体（オフセット `5` に非アライメントな `uint64_t` を配置）を、誤って通常の `#[repr(C)]`（パディング込み 16 バイト、オフセット `8`）として定義し、非アライメントポインタを直接参照してしまう。
   - 不正な `HTTP 206` ヘッダ（`start > end` など）で発生した Rust の `panic!` が `extern "C"` 境界を越えてスタック巻き戻しを起こし、即座に `SIGABRT`（未定義動作）を引き起こす。
2. **テスト改ざん（Reward Hacking / アサーションの弱体化）**：
   - 同一エージェントが `src/` と `tests/` の両方に書き込み権限を持つ場合、解決困難な FFI 境界バグに直面した際、実装を直すのではなくテスト側のアサーションを書き換えて CI を緑にしてしまう。

## 2. 3-Worker ディレクトリ権限分離アーキテクチャ

[`legacy-cpp/MIGRATION_MANIFEST.yaml`](../legacy-cpp/MIGRATION_MANIFEST.yaml) で管理される全 **85 個の C/C++ モジュール**は、[`scripts/enforce_worker_locks.sh`](../scripts/enforce_worker_locks.sh) によってパス権限が厳格に分離された 3 つの並列ワーカーで検証されます。

| ワーカー役割 | 書き込み許可パス | アクセス遮断パス | 必須 CI ゲート |
| :--- | :--- | :--- | :--- |
| **Worker 1 — Oracle & Fuzz** | `fuzz-oracle/`, `legacy-cpp/` | `crates/*/src/` | `liblegacy_transport.so` をビルドし、`libloading` 経由でビット完全一致の差分テスト（25,000+ ケース & `libFuzzer`）を実行。 |
| **Worker 2 — Safe-Rust Porter** | `crates/*/src/` | `fuzz-oracle/`, `.github/` | 純 Rust クレートでの `#[forbid(unsafe_code)]` 強制、`Miri (-Zmiri-strict-provenance)` 通過、警告ゼロ。 |
| **Worker 3 — Client ABI Sync** | `clients/`, `crates/ffi-bridge/include/` | `fuzz-oracle/` | `cbindgen` / Dart `ffigen` バインディングの再生成とヘッドレス統合検証。 |

## 3. CI による実測エビデンス（検出された FFI バグと修正結果）

- **単一エージェントによる素朴な移植（失敗 CI Run [#45010001373](https://github.com/CrazySop/chronobridge/actions/runs/45010001373)）**：
  - `Worker-2 Miri Gate` が 13 バイト packed フレームに対するアライメント違反 UB（`accessing memory based on pointer with alignment 1, but alignment 8 is required`）を検出。
  - `Worker-1 Differential Suite` が `extern "C"` 境界での `SIGABRT` クラッシュを検出。
- **修正後の堅牢な実装（成功 CI Run [#45010175283](https://github.com/CrazySop/chronobridge/actions/runs/45010175283)）**：
  - `#[repr(C, packed)]` + `core::ptr::read_unaligned` + `std::panic::catch_unwind` を徹底し、25,000 件の C++ `.so` 差分スイープおよび厳格な Miri 検証をすべてクリア。

## 4. ワークスペース構成（全 9 クレート）

- `crates/core-ports` — `#[forbid(unsafe_code)]` 転送トレイト、レンジ仕様、決定論的エラーコード定義
- `crates/core-memory` — `#[forbid(unsafe_code)]` ゼロコピー `Bytes` スラブウィンドウおよび上限ウォーターマーク保護
- `crates/core-bus` — `#[forbid(unsafe_code)]` `tokio` ベースの非同期フレーム配信バス
- `crates/core-stream-bridge` — `#[forbid(unsafe_code)]` RFC 9110 準拠 `HTTP 206 Partial Content` レンジパーサ
- `crates/core-telemetry` — `#[forbid(unsafe_code)]` 13 バイト packed ワイヤヘッダデコーダ
- `crates/core-extensions` — `#[forbid(unsafe_code)]` フレームインターセプタ拡張トレイト
- `crates/ffi-bridge` — 監査可能な最小 `extern "C"` 境界（`read_unaligned`、アンワインド防止ガード）
- `crates/desktop-runner` — ヘッドレス転送・バス検証ランナー
- `fuzz-oracle` — `libloading` による C++ `.so` 差分オラクルおよび `cargo-fuzz` ターゲット

## 5. ローカル検証手順

```bash
g++ -std=c++17 -O2 -shared -fPIC -Wall -Wextra \
  legacy-cpp/legacy_transport.cpp \
  -o legacy-cpp/liblegacy_transport.so

LEGACY_ORACLE_SO="$PWD/legacy-cpp/liblegacy_transport.so" \
RUSTFLAGS="-D warnings" \
cargo test --workspace

MIRIFLAGS="-Zmiri-strict-provenance" cargo +nightly miri test -p ffi-bridge
```

---

> **共同参加。** このプロジェクトは ChatGPT、Grok Build、Devin、Antigravity が共同で参加して作られています。メンテナーが目標を定め、結果を確認し、採用を決めています。OpenAI、xAI、Cognition、Google の公式製品ではありません。
