# 0001 — Engine strategy

- Status: Accepted
- Date: 2026-12-08

## Context

Building a browser engine is large. In 2026 we can (A) compose our own engine
from best-in-class crates, (B) embed the now-published `servo` crate, or (C) use
Blitz (Stylo + Taffy + Vello).

## Decision

Start with (A): a modular engine behind a `sora-browser::Engine` trait. Write the
DOM/session glue ourselves and reuse component crates (`html5ever`, `stylo`,
`taffy`, `parley`, `vello`, `boa_engine`).

## Consequences

- Full control and a genuine "build a browser" exercise.
- `Engine` is a trait, so Servo or Blitz can replace the native engine later
  without touching `sora-app`.
- More integration work up front than (B)/(C).