# sora-render

The GPU backend: creates the `wgpu` device/queue, owns the `vello` render target,
and uploads glyphs and images.

**This is the only crate permitted to use `unsafe`** (GPU/FFI glue). Every
`unsafe` block must be documented, and the crate intentionally does not carry
`#![forbid(unsafe_code)]`.