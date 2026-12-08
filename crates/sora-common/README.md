# sora-common

The Sora **kernel**. It depends on nothing but `std` (plus `thiserror` and
`tracing`) and must never grow I/O, DOM, networking or GPU concerns.

If two crates need a shared type, it belongs here.

## Contents

- `error` — the shared `Error`/`Result` pair.
- `units` — layout primitives such as `Px`.
- `logging` — one-call tracing setup.
- `prelude` — the curated `use sora_common::prelude::*`.
