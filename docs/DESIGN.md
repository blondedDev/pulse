# Design

What Pulse is allowed to look like, and where each decision is allowed to live.
If this file and the code disagree, the code is wrong.

The house language is **shadcn/ui for structure** and **Radix for behaviour**,
carried on `gpui-component`'s theme. Nothing here is a visual invention: every
value already has a home, and the rules below say which home.

## Why these two

**shadcn** ships tokens and primitives you own, rather than a component library
you import. `gpui-component` is built that way already — its default theme JSON
is `"author": "shadcn"` and its palette is shadcn's neutral scale. So this is a
continuation, not a migration.

**Radix** is unstyled behaviour: roles, focus management, keyboard semantics,
dismissal. gpui exposes the same surface through AccessKit (`Role`,
`AccessibleAction`, `Toggled`), so the rules below are enforceable rather than
aspirational.

## Where each value lives

| Dimension | Home | Status |
|---|---|---|
| Colour | `Theme::colors`, via `Colors::` | Tokyo Night dark base; optional `cover_skin` artwork tint |
| Radius | `Theme::radius`, `Theme::radius_lg` | Exists, underused |
| Motion | `Theme::motion` (`MotionTokens`) | Exists, **unused** — 29 literal durations in 15 values |
| Type size | `Theme::font_size`, driven by UI scale | Done |
| Spacing | **No home.** This file defines it | To build |
| Elevation | `Theme::shadow`, `focus_ring` | Exists |

## Rules

**R1 — Colour comes from `Colors::`.** No `rgb()`, `hsla()`, `black()` or
`white()` in a view. Current violations: 48.

**R2 — Radius comes from the theme.** `cx.theme().radius` for controls and
cards, `radius_lg` for dialogs and sheets. A literal radius is a bug. Current
violations: 25 `rounded*(px(…))` sites.

**R3 — Motion comes from `MotionTokens`.** A duration or easing curve written
inline is a bug. Map by role, not by feel:

| Role | Token | Was |
|---|---|---|
| Hover, press, focus ring | `duration_fast` (120 ms) | 100–150 |
| Panel slide, list change | `duration_normal` (180 ms) | 200–250 |
| View change, settings open | `duration_slow` (280 ms) | 300–360 |
| Cover fade, backdrop crossfade | `duration_slow` | 320 |

Anything above `duration_slow` is not motion — it is a delay, and belongs next
to the thing it delays, not in an animation.

**R4 — Spacing comes from the scale.** Multiples of 4, expressed in `rems` so it
follows `Theme::font_size` and therefore the UI-scale setting:

| Token | rem | px at 16 |
|---|---|---|
| `space_xs` | 0.25 | 4 |
| `space_sm` | 0.5 | 8 |
| `space_md` | 0.75 | 12 |
| `space_lg` | 1.0 | 16 |
| `space_xl` | 1.5 | 24 |
| `space_xxl` | 2.0 | 32 |

A gap that needs a value outside this table is a layout that needs redesigning,
not a new token. Current violations: 367 numeric `px()` literals.

**R5 — Every interactive element is reachable and announced.** Radix's rule,
carried through AccessKit:

- A control that does something carries a `Role`.
- Toggles carry `Toggled`, not just a colour change.
- Anything clickable is reachable by keyboard, and `Enter`/`Space` activate it.
- Escape dismisses whatever is on top, and only that.
- Focus is visible (`focus_ring`) and never lost when an overlay closes — the
  command palette already learned this the hard way.

**R6 — One owner per pattern.** Settings rows use `SettingGroup`/`SettingItem`.
Lists use `track_list`. Buttons use `gpui-component`'s `Button`. Never two
implementations of the same pattern in the same app.

**R7 — Components own layout; callers own behaviour.** Already the rule in
`crates/ui_components/src/doc.md`. A shared widget takes closures and does not
know what a track is.

## Enforcement

Rules without a gate decay. Each one becomes a check in CI, in this order of
cheapness:

1. `cargo fmt --check` (currently 186 files fail — fix once, then gate).
2. `cargo clippy -- -D warnings` (currently 2 warnings, both pre-existing).
3. `cargo test`.
4. A grep gate for R1–R4: no colour literals, no `rounded*(px(` outside
   `ui_components`, no `Duration::from_millis` outside `tokens.rs`, no numeric
   `px(` outside the scale.

The grep gate is the one that keeps this file true a year from now.
