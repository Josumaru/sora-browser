# sora-js

The scripting layer: embeds `boa_engine` and exposes `window` / `document`
bindings to page scripts.

The engine sits behind a boundary so it can be swapped (e.g. for `rquickjs`)
without disturbing the rest of the browser.