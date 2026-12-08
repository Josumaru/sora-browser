# 0002 — Render with wgpu, not gpui

- Status: Accepted
- Date: 2026-12-08

## Context

`wgpu` is a low-level portable GPU API; `gpui` is a high-level UI framework.

## Decision

Render page content with `wgpu` (via `vello`). A browser must paint an arbitrary
HTML/CSS tree — a custom scene — which is exactly wgpu/vello's job. Draw the app
chrome (toolbar, tabs) with `egui-wgpu` over the same window.

`gpui` is reconsidered only for elaborate chrome at Phase 6; it is pre-1.0 and
targets hand-written Rust UIs, not feeding a DOM through.

## Consequences

- One renderer and one event loop (winit) for the whole window.
- Full control over page painting; no framework fighting the engine.