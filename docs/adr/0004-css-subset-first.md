# 0004 — Ship a CSS v1 subset before full stylo

- Status: Accepted
- Date: 2026-12-08

## Context

Phase 2 needs computed styles to reach the "styled DOM" milestone. The plan's
target is `stylo` (Servo's CSS engine), but integrating it requires implementing
a large set of stylo DOM traits (`TElement`, `TNode`, `Element`, `TDocument`),
`StyleSheet` plumbing and selector-matching glue — a multi-day effort.

## Decision

Ship a small, self-contained CSS engine in `sora-dom::css` now: parsing
(`property: value` rules, comments stripped), type / class / id / descendant
selectors, a specificity cascade, and inline-`style` override, surfaced via
`Document::styled_dump`. It is intentionally limited (no layout-affecting
properties yet, no combinators beyond descendant).

## Consequences

- Phase 2's exit ("dump the styled DOM") is met without blocking on stylo.
- Real pages will not style correctly yet; that is expected for v1.
- `stylo` can replace `sora-dom::css` behind the same `styled_dump` surface
  later, so the public API stays stable.
