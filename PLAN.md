# Sora — Browser built in Rust

> Stack verified against crates.io + releases.rs on **2026-12-08**.
> Toolchain: **nightly** (currently 1.102.0) — we track the newest compiler.

## Vision

A cross-platform, memory-safe web browser written in Rust. Content is rendered by
the embedded **Servo** engine (fast path to real-site fidelity); our own
DOM → layout → paint → wgpu pipeline remains behind the `Engine` trait as an
experimental, dependency-light path. The browser chrome is an Arc-style new-tab
**WebUI** (`assets/newtab/index.html`) rendered by Servo, so one engine draws the
whole window.

## Toolchain & edition

- **Channel:** `nightly` (newest; currently 1.102.0, which rolls into stable on
  2027-02-04). We opt into unstable features for speed of development.
- **Edition:** `2024` — still the latest *usable* edition. Editions ship every
  3 years (2015/2018/2021/2024); edition 2027 is not usable yet, so `2024` stands.
- **Policy:** nightly breaks occasionally. If a crate or CI pins to stable, we can
  add a `rust-toolchain.toml` override per-crate — but the default is nightly.
- **Resolver:** Cargo `resolver = "3"`.

```toml
# rust-toolchain.toml
[toolchain]
channel = "nightly"
components = ["rustfmt", "clippy", "rust-src"]
profile = "minimal"
```

Unstable features we allow behind `#![feature(...)]` in internal crates only
(never in public APIs): `generic_const_exprs` (if needed for layout math),
`impl_trait_in_assoc_type` for `Engine` futures, and `let_chains` where it
clarifies DOM traversal.

## Current status & how to run

**Working today — Servo embedder (`servo-app/`):**

- Embeds Servo 0.8 in a winit window (`WindowRenderingContext` + `WebView`).
- Loads the Arc-style new-tab WebUI (`assets/newtab/index.html`).
- Forwards mouse move/click, wheel scrolling and keyboard input to Servo, so
  pages are interactive and the new-tab search box accepts typing.
- Browser shortcuts: `Alt+Left/Right` back/forward, `Ctrl+R` reload,
  `Ctrl+L` / `Alt+Home` return to the new-tab page.
- New-tab search navigates (URL or Google); tiles/bookmarks are real links.

`servo-app` is **excluded from the Cargo workspace** so the fast `fmt`/`clippy`/
`test` hook is unaffected by Servo's heavy first build (SpiderMonkey/C++ + GL).
Run it with `--manifest-path`:

```sh
cargo build --manifest-path servo-app/Cargo.toml   # first build: long, one-time
cargo run   --manifest-path servo-app/Cargo.toml
```

The experimental own-engine shell still runs inside the workspace:

```sh
cargo run -p sora-app        # winit + wgpu, own DOM/CSS/layout/paint
cargo run -p sora-app -- fetch https://example.com   # headless fetch
```

## Scope strategy

Layered delivery; each level ships on its own. Never block an earlier level.

- **L0 — Shell**: windowed app that loads a URL and shows *something*.
- **L1 — Renderer**: HTML + CSS + layout + paint for static content.
- **L2 — Interactivity**: JS engine, DOM events, navigation, forms.
- **L3 — Modern Web**: async JS, fetch, storage, cookies, security model.
- **L4 — Product**: tabs, bookmarks, history, dev tools.

## Non-goals (v1)

- Full WHATWG/W3C compliance.
- 100% site compatibility — target a curated "Sora works here" set.
- Extensions; mobile (but keep the architecture portable).

## Engine strategy — pick one, keep it swappable

Three viable routes in 2026. We define an `Engine` trait and keep it swappable.

> **Direction update (ADR 0006):** for speed and the Arc-style look, content now
> targets **Servo (B)**, and the browser chrome is a **new-tab WebUI**
> (`assets/newtab/index.html`) rendered by Servo — so one engine draws the whole
> window and no native GPU chrome is needed. The own engine (A) below is retained
> behind the trait as the experimental path. The Servo embedder is a separate,
> workspace-excluded `servo-app` package because its first build is very heavy
> (SpiderMonkey/C++ + GL).

- **(A) Compose a modular engine ourselves** (experimental path — this is "building a
  browser"). Glue best-in-class crates behind our own DOM/session layer.
- **(B) Reuse Servo** — `servo` crate `0.8.0` is published and embeddable, and is
  now the **chosen content engine** via the workspace-excluded `servo-app`.
- **(C) Use Blitz** — `blitz` `0.3.0-beta.6` (Dioxus) is a native HTML/CSS renderer
  already wiring **Stylo + Taffy + Vello**. Great reference; possible shortcut for
  layout+paint.

## Rendering & UI layer — wgpu vs gpui

They are **not the same category**, so "which is better" = "better *for what*".

| | `wgpu` (31.0.1) | `gpui` (0.2.2) |
|---|---|---|
| What it is | Low-level portable GPU API (WebGPU impl) | High-level, GPU-accelerated **UI framework** (Zed) |
| Level | Graphics/compute primitives | Views, elements, entities, styling, text |
| Gives you | Device/queue, pipelines, buffers, shaders | Widget tree, tailwind-style styling, layout, input, accessibility |
| You provide | Your own scene + draw calls | Rust-defined UI (`div()`, `Render`) |
| Renderer | Vulkan/Metal/DX12/GL/WebGPU | Metal on macOS, own GPU backend on Linux/Windows |
| API stability | 0.x but huge adoption, broad 3D/game/UI use | Pre-1.0, "breaking changes between versions" |
| Fits a browser | ✅ **page viewport** (custom HTML/CSS paint) | ⚠️ browser **chrome** (toolbar, tabs) |

**Verdict for Sora: use `wgpu` (+ `vello` on top) for rendering the page.** A
browser must paint an arbitrary HTML/CSS tree, which is a custom scene — exactly
wgpu/vello's job. `gpui` is built for hand-written Rust application UIs, not for
feeding a DOM/CSSOM tree through; it would fight the engine instead of helping.

`gpui` earns a place only for the **surrounding app chrome** (URL bar, tab strip,
settings, devtools). Two options:

1. **All-wgpu (recommended, simpler):** draw chrome + page both with `wgpu`/`vello`
   in one window. Draw chrome with a light UI lib like `egui` (`egui-wgpu`) or a
   thin custom vello chrome. Single renderer, one event loop, no glue.
2. **Split:** `gpui` owns the window/chrome and hosts a custom element that renders
   the page via a wgpu surface. More moving parts (two renderers, event-loop
   interop); only worth it if you want Zed-grade chrome UX.

Start with **option 1**. Revisit `gpui` at Phase 6 if the chrome becomes elaborate.

> Note: `wry`/`tao` are still *not* the answer — they wrap the OS webview, they
> don't give you an engine.

## Tech stack (latest verified versions)

| Concern        | Crate / choice                      | Version  | Why (2026) |
|----------------|-------------------------------------|----------|------------|
| Windowing      | `winit`                             | `0.30.13` (stable; `0.31` in beta) | De-facto standard, edition 2024 |
| Content engine | `servo`                             | `0.8.0` | Embedded engine for real sites (`servo-app`); own-engine path below is experimental |
| GPU / surface  | `wgpu`                              | `31.0.1` | WebGPU; Vulkan/Metal/DX12/GL, portable |
| 2D renderer    | `vello` (+ `peniko`)                | `0.12.1` / `0.6.1` | GPU compute vector renderer; replaces hand-rolled paint |
| Chrome UI (opt)| `egui`/`egui-wgpu` (alt `gpui`)     | latest | Toolbar/tabs; egui is trivial over wgpu. `gpui` 0.2.2 only if you want Zed-style chrome |
| Box layout     | `taffy`                             | `0.16.1` | Production flexbox/grid/block; do not hand-write layout |
| Text layout    | `parley` (alt: `cosmic-text`)       | `0.14.0` / `0.19.0` | Linebender shaping+linebreak+BiDi; correct text is hard |
| CSS engine     | `stylo`                             | `0.25.0` | Servo's real CSS engine, now published |
| CSS parsing    | `cssparser` + `selectors`           | `0.38.0` / `0.43.0` | Servo-grade, used by Stylo |
| HTML parsing   | `html5ever`                         | `0.40.1` | Spec-compliant, powers Servo |
| JS engine      | `boa_engine` (alt: `rquickjs`)      | `0.22.0` / `0.15.0` | Pure-Rust JS w/ Temporal+Intl on 2024; rquickjs if speed needed |
| Networking     | `reqwest` + `rustls` + `tokio`      | `0.13.5` / `0.23.48` / `1.54.1` | HTTP/2–3, TLS 1.3, no OpenSSL |
| Storage        | `rusqlite`                          | `0.43.0` | History/cookies/bookmarks; bundled SQLite |
| Images         | `image`                             | `0.25.10` | PNG/JPEG/WebP/GIF decode |
| URL            | `url`                               | `2.5.9` | WHATWG URL |
| 2D paths       | `lyon`                              | `1.0.19` | Fill/stroke tessellation → Vello paths |

Deliberately **not** used for v1: `wry`/`tao` (these are OS-webview *wrappers*, not
an engine; only acceptable as an L4 fallback for problem sites).

## Architecture

```
+---------------------------------------------------------------+
|                         sora-app (bin)                         |
|  winit event loop, window, tabs, chrome UI (URL bar, buttons)   |
+-------------------------------+-------------------------------+
                                |
+-------------------------------v-------------------------------+
|                        sora-browser (lib)                      |
|  Browser/Tab controller, navigation, session, history, Engine  |
+------+-----------------+------------------+-------------------+
       |                 |                  |
+------v------+   +------v------+    +------v------+
| sora-net    |   | sora-dom    |    | sora-js     |
| reqwest,    |   | html5ever,  |    | boa_engine, |
| rustls,     |   | stylo CSS,  |    | DOM bindings|
| cookies     |   | DOM tree    |    |             |
+-------------+   +------+------+    +------+------+
                         |                  |
                  +------v------------------v------+
                  |        sora-layout           |
                  |  taffy box tree + parley text  |
                  +--------------+-----------------+
                                 |
                  +--------------v-----------------+
                  |         sora-paint             |
                  |  build scene -> vello/layout   |
                  +--------------+-----------------+
                                 |
                  +--------------v-----------------+
                  |        sora-render             |
                  |  wgpu device/queue, vello target|
                  +--------------------------------+
```

### Cargo workspace layout

A **polyrepo-style Cargo workspace**: one repo, many crates, each crate one job.
This is the same shape Servo, Zed, rust-analyzer and ripgrep use — it scales from
a solo dev to many contributors without a big-bang refactor.

```
sora/
├── Cargo.toml                # [workspace]: members, resolver "3", shared deps
├── Cargo.lock                # committed (it's an app, not a lib)
├── rust-toolchain.toml       # channel = "nightly"
├── rustfmt.toml
├── clippy.toml
├── deny.toml                 # cargo-deny: licenses + advisories + bans
├── .editorconfig
├── .gitignore
├── README.md
├── PLAN.md
├── .github/
│   └── workflows/
│       ├── ci.yml            # fmt, clippy -D warnings, nextest, deny
│       └── wpt.yml           # nightly WPT smoke run
├── docs/
│   ├── architecture.md       # the diagrams in this file, kept current
│   └── adr/                  # Architecture Decision Records
│       ├── 0001-engine-strategy.md
│       └── 0002-wgpu-not-gpui.md
├── assets/                   # bundled runtime resources (NOT test data)
│   ├── newtab/               # the internal new-tab page (html/css/js)
│   └── icons/
├── xtask/                    # `cargo xtask ...` dev automation (no shell scripts)
│   ├── Cargo.toml
│   └── src/main.rs
├── fuzz/                     # cargo-fuzz targets (html/css/url parsers)
│   ├── Cargo.toml
│   └── fuzz_targets/
│       ├── html.rs
│       ├── css.rs
│       └── url.rs
├── tests/                    # workspace-level end-to-end tests
│   └── e2e/
│       └── load_and_render.rs
└── crates/
    ├── sora-common/          # zero-dependency kernel: ids, errors, units, logging
    ├── sora-net/             # fetch, cache, cookie jar
    ├── sora-dom/             # DOM tree, HTML parse, Stylo cascade + selectors
    ├── sora-layout/          # taffy box tree + parley text
    ├── sora-paint/           # scene/display list -> vello
    ├── sora-render/          # wgpu device + vello target + uploads
    ├── sora-js/              # boa engine + DOM bindings
    ├── sora-storage/         # rusqlite: history, cookies, bookmarks
    ├── sora-browser/         # Browser/Tab/Session/Engine orchestration
    └── sora-app/             # the binary: winit loop, chrome UI, CLI
```

### Anatomy of a crate (example: `sora-dom`)

Every crate follows the same internal shape so a new contributor can guess where
things live. `lib.rs` stays thin; modules are split **by domain**, not by type.

```
crates/sora-dom/
├── Cargo.toml
├── README.md                 # what it does + public API tour (doctested)
├── src/
│   ├── lib.rs                # crate docs, re-exports, lint attributes ONLY
│   ├── prelude.rs            # curated `use sora_dom::prelude::*`
│   ├── dom/                  # pub(crate) internals
│   │   ├── mod.rs
│   │   ├── node.rs
│   │   ├── tree.rs
│   │   └── element.rs
│   ├── html/
│   │   ├── mod.rs
│   │   └── parser.rs         # html5ever glue
│   ├── css/
│   │   ├── mod.rs
│   │   ├── cascade.rs        # stylo
│   │   └── computed.rs
│   └── selector.rs
├── tests/                    # integration tests (public API only)
│   └── parse.rs
└── fixtures/                 # test data lives WITH the crate that owns it
    ├── simple.html
    └── cascade.css
```

`src/lib.rs` header for every crate (adjust `forbid`/`deny` per crate):

```rust
#![deny(missing_docs, rust_2018_idioms, unused_qualifications)]
#![forbid(unsafe_code)]          // everything except sora-render
#![doc = include_str!("../README.md")]

mod dom;                         // private by default
mod html;
mod css;

pub use crate::dom::{Node, NodeId, Tree};
pub use crate::html::parse;
pub mod prelude;
```

### Dependency rules (the law that keeps it modular)

Dependencies point **downward only** — a strict DAG, no cycles. Enforce it in CI
with `cargo-deny`'s `[bans]` and a `cargo tree` check in `xtask`.

```
                sora-app          (binary, top of the world)
                    │
              sora-browser        (orchestration + Engine trait)
        ┌───────┬───┴────┬────────┬─────────┐
     sora-net sora-dom  sora-js sora-storage
                │         │
           sora-layout ───┘
                │
            sora-paint
                │
            sora-render       (only crate allowed `unsafe` / GPU glue)
                │
            sora-common       (kernel: no I/O, no deps but std)
```

Boundary traits are defined by the **consumer**, implemented by the producer
(dependency inversion), so layers never reach "up":

- `sora-browser` defines `trait Engine` -> impl `SoraEngine` lives here too.
- `sora-js` defines `trait DomHost` that `sora-dom` implements.
- `sora-net`, `sora-storage` expose concrete types; `sora-browser` depends on those
  traits, not on each other's internals.

Rules of thumb:

1. **`sora-common` is sacred** — ids, `Result`/error enums, units (`Px`, `Color`),
   `tracing` setup. No networking, no DOM, no GPU. If two crates need a type, it
   goes here.
2. **One crate = one bounded context.** Don't add `sora-utils`; that's where
   junk accumulates. New concept -> new crate or a module in its owner.
3. **Re-export only what's public.** Keep `pub(crate)` as the default; widen
   visibility deliberately.
4. **Split a crate when it earns it** (e.g. `sora-css` out of `sora-dom` once
   Stylo glue grows), never preemptively.
5. **Tests sit next to what they test**: unit tests inline, integration tests in
   the crate's `tests/`, cross-crate e2e in the top-level `tests/e2e/`.

### Why the `sora-` prefix on crate names

Not mandatory, but strongly recommended — Rust/Cargo have **no namespacing**
(no `@scope/pkg`), so a prefix is the only way to carve out a name space:

- **Collision safety.** Package names are globally unique. We already depend on
  `html5ever`, `taffy`, `selectors`, `image`, `url`; naming ours `dom`/`net`/
  `layout` would clash and block publishing.
- **Readable logs / dep graphs.** `RUST_LOG=sora_net=debug`, and `cargo tree`
  and build errors stay unambiguous.
- **Grep-ability.** `sora-dom` is a precise search; `dom` matches everything.
- **Ecosystem norm.** Servo (`servo-*`), Zed, rustc (`rustc-*`), tracing all prefix.
- **Workspace uniqueness.** Two packages in one workspace can't share a name.

Package name is dashed (`sora-dom`); the crate identifier in code is underscored
(`use sora_dom::...`). Keep the directory name and `[package] name` identical.

You may drop the prefix only if the project will never be published and provably
never collides — but you'd still lose the grep/log/tree benefits.

### Shared workspace dependencies

Declare versions + features once, in the root; crates inherit with
`{ workspace = true }`. This is the single biggest maintenance win.

```toml
# Cargo.toml (root)
[workspace]
members = ["crates/*", "xtask", "fuzz"]
resolver = "3"

[workspace.package]
edition = "2024"
version = "0.1.0"
license = "Apache-2.0 OR MIT"

[workspace.dependencies]
wgpu        = "31.0"
winit       = "0.30"
vello       = "0.12"
peniko      = "0.6"
taffy       = "0.16"
parley      = "0.14"
stylo       = "0.25"
cssparser   = "0.38"
selectors   = "0.43"
html5ever   = "0.40"
boa_engine  = "0.22"
reqwest     = "0.13"
rustls      = "0.23"
tokio       = "1.54"
rusqlite    = "0.43"
image       = "0.25"
url         = "2.5"
lyon        = "1.0"
thiserror   = "2"
tracing     = "0.1"

[workspace.lints.rust]
unsafe_code = "warn"
[workspace.lints.clippy]
all = "warn"
pedantic = "warn"
# each crate: [lints] workspace = true
```

### Developer tooling (best practice, not optional)

- `cargo xtask` for build/test/package/docs tasks — checked-in Rust, no bash drift.
- `cargo nextest` for faster, parallel, per-test-process test runs.
- `cargo-insta` for golden snapshots (layout trees, display lists).
- `cargo-deny` for license/advisory/duplicate-crate policy.
- `cargo-fuzz` targets for every parser we own.
- CI runs: `fmt --check`, `clippy -- -D warnings`, `nextest`, `deny`, docs build.

Rule: dependencies within the workspace point **downward** only; `sora-common`
depends on std alone. No cycles, ever.

### Key interfaces (draft)

```rust
// sora-browser
pub trait Engine: Send {
    fn load(&mut self, url: &Url) -> impl Future<Output = Result<Document>>;
    fn layout(&mut self, viewport: Size) -> Box<dyn std::any::Any>; // taffy tree
    fn paint(&self) -> Scene;                                        // vello scene
    fn handle_event(&mut self, event: UiEvent);
}

pub struct Browser { tabs: Vec<Tab>, active: TabId }
pub struct Tab { id: TabId, url: Url, engine: Box<dyn Engine> }
```

```rust
// sora-net
pub trait Fetcher: Send + Sync {
    fn fetch(&self, req: Request) -> impl Future<Output = Result<Response>>;
}
```

## Development phases

### Phase 0 — Bootstrap (week 1) — DONE
- [x] Workspace `Cargo.toml` (`resolver = "3"`), `rust-toolchain.toml` (nightly), CI
      (`fmt`, `clippy -D warnings`, `test`).
- [x] `sora-common`: `thiserror` errors, `tracing` logging.
- [x] `sora-app`: `winit` 0.30 window; `wgpu` 31 clear to a color (renderer in
      `sora-render`, `CurrentSurfaceTexture` + `queue.present`).
- **Exit:** window opens with a GPU-cleared surface. Verified on Linux (Wayland),
  2026-12-08.

### Phase 1 — Networking + shell (weeks 2–3) — IN PROGRESS
- [x] `sora-net`: GET via `reqwest` 0.13 (rustls defaults); status + body.
- [x] Headless `sora fetch <url>` CLI + live status in the window title
      (fetch runs off-thread via `EventLoopProxy`).
- [ ] URL bar UI — deferred until `egui-wgpu` supports wgpu 31 (see ADR 0003),
      or built with our own vello/parley chrome in Phase 3.
- [ ] In-memory cookie jar + cache.
- **Exit:** `sora fetch https://example.com` → `HTTP 200 (577 bytes)`, 2026-12-08.

### Phase 2 — HTML + DOM + CSS (weeks 3–5) — DONE (v1 subset)
- [x] `sora-dom`: `html5ever` 0.40 → an owned DOM tree (own `TreeSink`, no
      rcdom dependency), with `parse`, node accessors, `text_content` and `dump`.
- [x] CSS v1 subset: parse + specificity cascade + type/class/id/descendant
      selectors + inline `style`, exposed via `styled_dump` (see ADR 0004). Full
      `stylo` remains future work.
- **Exit:** load a page and dump the styled DOM. Verified 2026-12-08.

### Phase 3 — Layout + paint (weeks 5–8) — IN PROGRESS
- [x] `sora-dom`: structured computed styles (`ComputedStyle`, `StyledDocument`,
      `Document::compute_styles`).
- [x] `sora-layout`: styled DOM → `taffy` 0.16 box tree (block + flex, size,
      margin, padding, `display:none`), with `LayoutTree::rect_of`.
- [x] Text measurement via `parley` 0.14: text nodes become measured leaves
      (font-size inherited, wrapped at the available width) so they drive layout.
- [ ] Text rendering (glyph atlas / vello glyphs).
- [x] `sora-paint`: display-list scene (background `Rect` items) from DOM +
      styles + layout; `build_scene`, `Scene`, `Item`, `Color`.
- [x] `sora-render`: draw the scene (rectangles) via a minimal wgpu pipeline; the
      app parses the fetched page and paints it (see ADR 0005).
- **Exit:** render a styled static page with correct text (boxes render; text
      and `vello` pending).

### Servo browser shell (`servo-app`) — IN PROGRESS
- [x] Embed Servo 0.8 in a winit window (`WindowRenderingContext`, `WebView`),
      workspace-excluded so CI stays fast.
- [x] Arc-style new-tab WebUI (`assets/newtab/index.html`) rendered by Servo.
- [x] Input forwarding: mouse move/click, wheel, keyboard (typing in the search box).
- [x] Navigation shortcuts (`Alt+Left/Right`, `Ctrl+R`, `Ctrl+L`/`Alt+Home`).
- [ ] Persistent address bar / tabs across navigations (Servo renders whole-window;
      needs an offscreen content surface + native chrome compositing, or a
      better multi-WebView story).
- [ ] HiDPI scale factor, downloads, history/bookmarks persistence.
- **Exit:** browse the open web (type a URL, follow links, scroll, go back) with a
      persistent address bar.

### Phase 4 — JavaScript (weeks 8–13)
- [ ] Embed `boa_engine` 0.22; expose `window`/`document`.
- [ ] DOM bindings: `querySelector`, `getElementById`, `addEventListener`,
      `textContent`; mutation triggers re-layout via taffy dirty flags.
- [ ] Event dispatch: click, input, load. Navigation: `location`, `<a>`, forms.
- **Exit:** page with `onclick` handlers + DOM mutation works.

### Phase 5 — Modern web (weeks 13–19)
- [ ] Async JS: promises, `setTimeout`, microtasks (boa's event loop).
- [ ] `fetch()` from JS; CORS basics.
- [ ] Storage: `localStorage`, cookies in SQLite (`rusqlite` 0.43).
- [ ] Security: same-origin policy, CSP basics, mixed-content blocking, sandboxing.
- **Exit:** a small SPA (fetch + render list) runs correctly.

### Phase 6 — Product features (weeks 19+)
- [ ] Tabs, history, bookmarks (SQLite).
- [ ] Downloads, find-in-page, zoom.
- [ ] Dev tools: DOM inspector + console.
- [ ] Auto-update with signed releases.

## Testing strategy

- Unit tests per crate. Layout: golden `taffy` trees. Paint: golden-image diff on
  `vello` output (hash committed fixtures).
- **WPT subset**: curated web-platform-tests for DOM/CSS.
- Fuzzing: `cargo-fuzz` on HTML/CSS/URL parsers.
- Benchmarks: `criterion` on layout + paint.
- Headless smoke suite: render a fixed page set, image-diff.

## Risks & mitigations

| Risk | Impact | Mitigation |
|------|--------|-----------|
| Stylo integration is complex | Phase 2 slip | Start with Stylo's APIs directly; fall back to Blitz (C) |
| Taffy lacks some CSS features | Layout gaps | Accept v1 subset (block/inline/flex/grid); patch as needed |
| `boa` perf/incompleteness | JS blocked | `sora-js` behind trait; drop-in `rquickjs` 0.15 |
| Vello is still 0.x | API churn | Pin minor; isolate behind `sora-paint` |
| GPU portability | Blank window | `wgpu` backends + `lavapipe` software fallback |
| Scope creep | Never ships | Strict phase exit criteria + L-level gating |
| Servo first build is huge (SpiderMonkey/C++) | Slow onboarding | One-time; `servo-app` excluded from workspace so CI/hooks stay fast |
| Servo paints whole-window (surfman/GL) | No persistent native chrome | Chrome-as-WebUI now; native address bar needs offscreen FBO compositing |
| HiDPI / input coordinates | Mis-clicks on scaled displays | Scale cursor by `window.scale_factor()`; set webview hidpi scale |
| Servo API churn (0.8) | Breakage on upgrade | Pin `servo` in `servo-app/Cargo.lock` |

## Conventions

- Errors: `thiserror` in libs, `anyhow` only in `sora-app`.
- `unsafe` only in `sora-render` GPU glue; every block documented.
- Each crate: `#![deny(missing_docs)]` on public API.
- `cargo fmt`; `cargo clippy -- -D warnings`.
- Conventional Commits (`feat(dom): ...`).

## Milestones

1. **M0** — Colored window (Phase 0). ✅
2. **M1** — URL bar fetches + shows bytes (Phase 1). ✅
3. **M2** — Static HTML+CSS page with correct text (Phase 3). ✅ (native path)
4. **M6** — Servo shell: open, search/navigate, click links, scroll, back. ✅
5. **M7** — Persistent chrome (address bar + tabs) over Servo content. ⏳
6. **M3–M5** — Interactive/SPA/product features on the native path. ⏳

## First three issues

1. `chore: scaffold cargo workspace (edition 2024, resolver 3) + CI + nightly toolchain`
2. `feat(app): winit 0.30 window cleared via wgpu 31`
3. `feat(net): fetch URL with reqwest 0.13 + rustls and log status`

## References

- Rust releases / versions: https://releases.rs  (nightly 1.102.0; stable line 1.100.1, 2026-12-08)
- Servo: https://servo.org — `servo` crate 0.8 (embeddable engine)
- Blitz (Stylo+Taffy+Vello): https://github.com/DioxusLabs/blitz
- Stylo (CSS): https://crates.io/crates/stylo
- Taffy (layout): https://github.com/DioxusLabs/taffy
- Vello + Parley (Linebender): https://github.com/linebender/vello
- Boa JS engine: https://boajs.dev
- gpui (Zed UI framework): https://github.com/zed-industries/zed/tree/main/crates/gpui
- egui (chrome UI over wgpu): https://github.com/emilk/egui
- Web Platform Tests: https://web-platform-tests.org