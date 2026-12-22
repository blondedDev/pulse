//! The house scale.
//!
//! Every geometric value in the UI comes from here or from `Theme`; a literal
//! number written at a call site is a bug. See `docs/DESIGN.md`, rules R2–R4.
//!
//! Spacing is the one dimension `gpui-component` does not resolve into `Theme`
//! (its theme *schema* accepts `spacing`, but the resolved struct in 0.7.0 has
//! no field for it), so the scale lives here. Radius and motion are already on
//! `Theme` and must be read from `cx.theme()` rather than duplicated.
//!
//! The steps are expressed in `rems` on purpose: `settings_store` writes the
//! UI-scale setting into `Theme::font_size`, so a rem-based scale follows that
//! setting for free, while a `px()` scale would stay fixed and grow cramped on
//! a high-DPI display.

use gpui::{Rems, rems};

/// 4 px. Icon-to-label gaps, the inside of a tight row.
pub const SPACE_XS: Rems = rems(0.25);
/// 8 px. Between related controls.
pub const SPACE_SM: Rems = rems(0.5);
/// 12 px. Default gap between items in a row.
pub const SPACE_MD: Rems = rems(0.75);
/// 16 px. Page padding, the gap between a panel's edge and its content.
pub const SPACE_LG: Rems = rems(1.0);
/// 24 px. Between groups inside a panel.
pub const SPACE_XL: Rems = rems(1.5);
/// 32 px. Between a panel and the content around it.
pub const SPACE_XXL: Rems = rems(2.0);

/// The scale in order, for tests and for anything that needs to walk it.
pub const SPACE_SCALE: [Rems; 6] = [
    SPACE_XS, SPACE_SM, SPACE_MD, SPACE_LG, SPACE_XL, SPACE_XXL,
];

#[cfg(test)]
mod tests {
    use super::*;

    /// The steps are a scale, not a pile of numbers: strictly ascending, all on
    /// the 4 px grid at the default rem size, and each at most double the one
    /// before it so no gap is unreachable by two smaller steps.
    #[test]
    fn the_spacing_scale_is_a_scale() {
        let px: Vec<f32> = SPACE_SCALE.iter().map(|r| r.0 * 16.).collect();
        assert_eq!(px, [4., 8., 12., 16., 24., 32.]);
        for step in &px {
            assert_eq!(step % 4., 0., "{step} is off the 4 px grid");
        }
        for pair in px.windows(2) {
            assert!(pair[0] < pair[1], "the scale must ascend");
            assert!(pair[1] <= pair[0] * 2., "a step must be reachable in twos");
        }
    }
}
