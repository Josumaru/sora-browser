# 0005 — Draw the scene with a minimal wgpu pipeline before vello

- Status: Accepted
- Date: 2026-12-08

## Context

Phase 3 wants the display-list `Scene` on screen. `vello` is the plan's renderer,
but it pulls its own `wgpu` integration and 0.x API churn, and we already own a
`wgpu` surface/device in `sora-render`.

## Decision

Start with a tiny hand-written `wgpu` pipeline in `sora-render`: one shader, one
vertex format (`vec2` position in clip space + `vec4` color), and a dynamic
vertex buffer rebuilt per frame from the scene's rectangles. The app parses the
fetched HTML into a `Document`, lays it out, and paints it each frame.

## Consequences

- Pages render (background boxes + canvas) without adding a renderer dependency.
- `vello` remains the target for paths, gradients, glyphs and clipping; it can
  replace `create_pipeline`/`build_vertices` behind the same `Renderer::render`.
- Rectangles are sorted by DOM order (painter's order); proper stacking/z-index
  is future work.
