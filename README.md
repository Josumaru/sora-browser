# Sora

A cross-platform, memory-safe web browser written in Rust.

See [`PLAN.md`](PLAN.md) for the architecture, roadmap and stack. This repo is a
Cargo workspace: one crate per bounded context under `crates/`.

## Layout

| Crate | Responsibility |
|-------|----------------|
| `sora-common` | Kernel: ids, errors, units, logging (std-only deps) |
| `sora-net`    | Fetch, cache, cookies |
| `sora-dom`    | DOM tree, HTML parsing, CSS cascade |
| `sora-layout` | Box tree (taffy) + text layout (parley) |
| `sora-paint`  | Display list / scene -> vello |
| `sora-render` | wgpu device + vello target (only crate allowed `unsafe`) |
| `sora-js`     | JS engine (boa) + DOM bindings |
| `sora-storage`| History, cookies, bookmarks (SQLite) |
| `sora-browser`| Orchestration: tabs, sessions, `Engine` boundary |
| `sora-app`    | The `sora` binary: winit loop + chrome UI |

## Development

```sh
cargo xtask fmt      # format
cargo xtask lint     # clippy -D warnings
cargo xtask test     # nextest (falls back to cargo test)
cargo xtask ci       # fmt + lint + test
cargo run -p sora-app
```

Toolchain: **nightly** (pinned in `rust-toolchain.toml`).
