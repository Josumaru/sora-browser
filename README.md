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
cargo xtask install-hooks   # enable the pre-commit gate (fmt + clippy + test)
cargo xtask fmt             # format
cargo xtask lint            # clippy -D warnings
cargo xtask test            # cargo test --workspace
cargo xtask ci              # fmt + lint + test
cargo run -p sora-app
```

A committed `pre-commit` hook (`.githooks/pre-commit`) blocks commits that fail
`fmt`, `clippy -D warnings`, or tests. Enable it once per clone with
`cargo xtask install-hooks`.

Toolchain: **nightly** (pinned in `rust-toolchain.toml`).
