# 0003 — egui chrome deferred until it supports wgpu 31

- Status: Accepted
- Date: 2026-12-08

## Context

The plan (ADR 0002) uses `egui-wgpu` for browser chrome. As of this writing the
latest `egui-wgpu` (0.38.0) depends on **`wgpu ^30`**, while Sora pins the latest
**`wgpu 31`**. Two wgpu majors cannot share a device or surface, so egui cannot
paint into our window today.

## Decision

Keep `wgpu 31` for the engine (the user's requirement is the newest stack). For
Phase 1, expose networking through a headless `sora fetch <url>` command and a
live **window-title status** update (fetched off-thread via an `EventLoopProxy`),
instead of an egui URL bar.

## Consequences

- Phase 1 ships real networking without blocking on egui.
- The URL bar / chrome returns when either (a) `egui-wgpu` supports `wgpu 31`, or
  (b) we render chrome ourselves with the vello/parley text pipeline (Phase 3),
  which is the "all-wgpu" direction from ADR 0002.
- Only one wgpu version in the tree; no duplicate-device hazard.
