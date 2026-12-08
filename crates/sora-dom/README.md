# sora-dom

The document model: a DOM tree, HTML parsing (`html5ever`) and the CSS cascade
(`stylo` + `selectors` + `cssparser`).

Modules are organized by domain (`dom/`, `html/`, `css/`), not by type. The
crate exposes only what downstream crates need; internals stay `pub(crate)`.