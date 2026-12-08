# sora-paint

Walks the laid-out box tree and builds a renderer-agnostic scene / display list
(rects, paths via `lyon`, glyph runs, images) that `sora-render` submits to
`vello`.