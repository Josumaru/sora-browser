# 0006 — Adopt Servo for content; build chrome as a new-tab WebUI

- Status: Accepted
- Date: 2026-12-08

## Context

The goal changed to "use Servo for speed" and "make the UI look like the Arc
screenshot". Two hard constraints shape the design:

1. `servo` 0.8 embeds via winit + **surfman (GL)** and paints the page to the
   **whole window** (`WindowRenderingContext`). It does not share a `wgpu` device.
2. The Arc chrome (left sidebar, search, icon grid) would normally need an
   immediate-mode UI toolkit (`egui`/`gpui`) on `wgpu` — a second GPU stack that
   cannot composite onto Servo's GL surface without offscreen/FBO plumbing.

Its first build also bundles **SpiderMonkey** and hundreds of servo-* crates.

## Decision

- **Content engine:** Servo (option B). Keep our native engine behind the
  `Engine` trait as a fallback/experiment.
- **Chrome:** a **new-tab WebUI** — `assets/newtab/index.html` (HTML/CSS that
  reproduces the Arc layout: traffic lights, nav, search pill, app grid,
  "Personal" bookmarks, bottom bar, glassmorphism content area). Servo renders it
  like any page, so a single engine draws the entire window. No native chrome.
- **Packaging:** the Servo embedder lives in a separate `servo-app` package
  excluded from the Cargo workspace, so fast `fmt`/`clippy`/`test` hooks and the
  in-progress native engine are unaffected by Servo's build cost.

## Consequences

- Real pages render through Servo; the Arc look comes from the WebUI, not a GPU
  UI framework.
- The Servo first build is a heavyweight, one-time compile (SpiderMonkey/GL);
  expect long build times and system-toolchain requirements.
- `sora-dom/layout/paint/render` remain as the experimental own-engine path.