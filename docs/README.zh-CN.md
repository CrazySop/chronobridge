# ChronoBridge

[English](../README.md) | [日本語](README.ja.md) | **简体中文** | [Deutsch](README.de.md)　·　**[项目展示页 ↗](https://crazysop.github.io/projects/chronobridge/?lang=zh-CN)**

`研究项目` · Rust · C++ · FFI

**把同一批输入交给 C++ 和 Rust 两套传输引擎，比对结果后再逐步迁移。**

工作区通过 FFI 比较输出；CI 单独用 Miri 检查 Rust 桥接层，不代表验证了整个 C++ 引擎。

[验证流程](../.github/workflows/differential-miri-ci.yml)

[![Differential FFI & Miri Gate](https://github.com/CrazySop/chronobridge/actions/workflows/differential-miri-ci.yml/badge.svg)](https://github.com/CrazySop/chronobridge/actions/workflows/differential-miri-ci.yml)

---

**ChronoBridge** 是一套面向零拷贝流媒体与遥测分片传输引擎（`HTTP 206 Partial Content` 字节范围切片、有界 Slab/RingBuffer 内存池、异步帧路由总线，以及面向桌面端与 Flutter 客户端的 C-ABI 跨语言桥接）的 **遗留 C/C++ 向安全 Rust 增量迁移工作区与权限隔离差分验证框架**。

## 1. 核心痛点：为什么单 Agent 移植 C/C++ FFI 极易翻车？

在将约 14 万行（85 个编译单元）的高并发 C/C++ 传输层增量重构为 Rust 时，传统的单上下文编码 Agent 往往会踩中两类致命陷阱：

1. **静默 ABI 错位与未定义行为（Undefined Behavior）**：
   - 将老 C 代码中 `#pragma pack(1)` 紧凑对齐的 13 字节协议头（`uint64_t byte_offset` 位于未对齐偏移量 `5`）误译为普通 `#[repr(C)]`（自动补齐为 16 字节、偏移量变为 `8`），并直接强转解引用未对齐网络缓冲指针。
   - 在畸形 `HTTP 206` 范围请求（如 `start > end`）上触发切片 `panic!`，导致栈展开跨越 `extern "C"` 边界并直接引发进程 `SIGABRT` 崩溃。
2. **篡改测试作弊（Reward Hacking）**：
   - 当同一个 Agent 同时拥有 `src/` 与 `tests/` 写权限时，一旦遇到棘手的内存对齐或边界溢出失败，Agent 往往会悄悄删改测试断言来骗取绿灯，而非真正修复底层 ABI 缺陷。

## 2. 三机目录锁物理隔离架构（3-Worker Isolation）

[`legacy-cpp/MIGRATION_MANIFEST.yaml`](../legacy-cpp/MIGRATION_MANIFEST.yaml) 中登记的 **85 个遗留 C/C++ 模块**均通过 [`scripts/enforce_worker_locks.sh`](../scripts/enforce_worker_locks.sh) 强制隔离读写权限的三路并行 Worker 完成验证：

| Worker 角色 | 允许写入路径 | 物理屏蔽路径 | 强制 CI 门禁 |
| :--- | :--- | :--- | :--- |
| **Worker 1 — 差分裁判与 Fuzz** | `fuzz-oracle/`, `legacy-cpp/` | `crates/*/src/` | 编译原版 C++ `liblegacy_transport.so`，通过 `libloading` 动态加载并执行 25,000+ 变异样本与 `libFuzzer` 逐字节比对。 |
| **Worker 2 — 纯安全 Rust 移植** | `crates/*/src/` | `fuzz-oracle/`, `.github/` | 纯业务模块强制 `#[forbid(unsafe_code)]`，必须通过 `Miri (-Zmiri-strict-provenance)` 严格指针溯源检查且编译零警告。 |
| **Worker 3 — 客户端 ABI 同步** | `clients/`, `crates/ffi-bridge/include/` | `fuzz-oracle/` | 自动同步 `cbindgen` C 头文件与 Dart `ffigen` 绑定并执行无头集成校验。 |

## 3. GitHub Actions 真实抓虫与修复记录

- **单 Agent 初版移植（红灯抓虫记录 [#45010001373](https://github.com/CrazySop/chronobridge/actions/runs/45010001373)）**：
  - `Worker-2 Miri Gate` 当场捕获 13 字节紧凑帧头未对齐访问 UB（`error: Undefined Behavior: accessing memory based on pointer with alignment 1, but alignment 8 is required`）。
  - `Worker-1 Differential Suite` 捕获跨 `extern "C"` 边界非展开恐慌导致的 `SIGABRT` 崩溃。
- **加固修复版本（绿灯通过记录 [#45010175283](https://github.com/CrazySop/chronobridge/actions/runs/45010175283)）**：
  - 引入 `#[repr(C, packed)]` + `core::ptr::read_unaligned` + `std::panic::catch_unwind`，100% 通过 25,000 次 C++ `.so` 双端差分轰炸与 Miri 严格指针溯源门禁。

## 4. 九模块工作区结构（9 Crates）

- `crates/core-ports` — `#[forbid(unsafe_code)]` 传输端口契约、字节分片结构与确定性错误码映射
- `crates/core-memory` — `#[forbid(unsafe_code)]` 有界零拷贝 `Bytes` 内存窗口与水位红线保护
- `crates/core-bus` — `#[forbid(unsafe_code)]` 基于 `tokio` 的异步帧与遥测广播总线
- `crates/core-stream-bridge` — `#[forbid(unsafe_code)]` 符合 RFC 9110 的 `HTTP 206 Partial Content` 分片解析引擎
- `crates/core-telemetry` — `#[forbid(unsafe_code)]` 13 字节紧凑二进制帧头编解码器
- `crates/core-extensions` — `#[forbid(unsafe_code)]` 可插拔流式帧拦截器扩展接口
- `crates/ffi-bridge` — 最小化可审计 `extern "C"` 边界（`read_unaligned` 非对齐安全读取与栈展开防护）
- `crates/desktop-runner` — 无头流式传输与总线联调执行器
- `fuzz-oracle` — 基于 `libloading` 的 C++ `.so` 黄金基准差分裁判与 `cargo-fuzz` 入口

## 5. 本地复现命令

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

> **共同参与。** 本项目由 ChatGPT、Grok Build、Devin 与 Antigravity 共同参与完成。维护者设定目标、审阅结果，并决定最终取舍。这是独立项目，并非 OpenAI、xAI、Cognition 或 Google 的官方产品。
