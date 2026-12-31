use bss_domain::{NetFlow, PriorityTier};
use gpui_kit::{hsla, Hsla};

/// Visualization color mode for stations on the map canvas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MapColorMode {
    #[default]
    District,
    Priority,
    NetFlow,
}

/// High-contrast, perceptually separated 15-color palette (H, S, L) ordered so
/// consecutive district indices are maximally distinguishable and readable on
/// both dark and light cartographic backgrounds.
const DISTRICT_PALETTE_HSL: [(f32, f32, f32); 15] = [
    (0.54, 0.86, 0.56), // Electric Cyan
    (0.05, 0.88, 0.58), // Vivid Coral
    (0.39, 0.72, 0.48), // Emerald Green
    (0.76, 0.78, 0.62), // Violet Orchid
    (0.12, 0.90, 0.55), // Amber Gold
    (0.92, 0.80, 0.60), // Magenta Rose
    (0.61, 0.82, 0.60), // Cobalt Blue
    (0.26, 0.74, 0.50), // Lime Chartreuse
    (0.01, 0.84, 0.60), // Crimson Red
    (0.48, 0.76, 0.48), // Teal Jade
    (0.84, 0.72, 0.62), // Plum Lavender
    (0.17, 0.84, 0.52), // Warm Ochre
    (0.67, 0.76, 0.62), // Indigo Periwinkle
    (0.33, 0.68, 0.50), // Mint Leaf
    (0.96, 0.78, 0.58), // Ruby Pink
];

const NEUTRAL_FLOW_HSLA: Hsla = hsla(0.60, 0.12, 0.56, 1.0);

/// Returns an accessible high-contrast color for `district_idx`, wrapping
/// modulo the palette length so any dynamic `K >= 1` is supported.
#[must_use]
pub fn district_color(district_idx: usize) -> Hsla {
    let (hue, saturation, lightness) =
        DISTRICT_PALETTE_HSL[district_idx % DISTRICT_PALETTE_HSL.len()];
    hsla(hue, saturation, lightness, 1.0)
}

/// Returns the color for a station's operational priority tier, ranging from
/// critical Tier 1 (warm coral/red) to quiet Tier 4 (cool slate/blue).
#[must_use]
pub fn priority_color(tier: PriorityTier) -> Hsla {
    match tier {
        PriorityTier::Tier1 => hsla(0.02, 0.86, 0.58, 1.0),
        PriorityTier::Tier2 => hsla(0.09, 0.88, 0.55, 1.0),
        PriorityTier::Tier3 => hsla(0.46, 0.66, 0.47, 1.0),
        PriorityTier::Tier4 => hsla(0.60, 0.36, 0.56, 1.0),
    }
}

/// Returns a diverging color for station `net_flow` relative to `max_abs_flow`,
/// distinguishing surplus (`> 0`, emerald/teal) from deficit (`< 0`, coral/crimson).
#[must_use]
// Reason: `i32` flow magnitude fits well within `f32` precision for color interpolation.
#[allow(clippy::cast_precision_loss)]
pub fn net_flow_color(net_flow: NetFlow, max_abs_flow: i32) -> Hsla {
    if net_flow.0 == 0 || max_abs_flow <= 0 {
        return NEUTRAL_FLOW_HSLA;
    }

    let denom = (max_abs_flow as f32).max(1.0);
    let magnitude = (net_flow.0.saturating_abs() as f32 / denom).clamp(0.15, 1.0);

    if net_flow.0 > 0 {
        // Surplus: cool cyan-emerald scaling up in saturation with magnitude.
        let hue = 0.45 - 0.03 * magnitude;
        let saturation = 0.40 + 0.45 * magnitude;
        let lightness = 0.56 - 0.08 * magnitude;
        hsla(hue, saturation, lightness, 1.0)
    } else {
        // Deficit: warm coral-crimson scaling up in saturation with magnitude.
        let hue = 0.02 - 0.02 * magnitude;
        let saturation = 0.42 + 0.46 * magnitude;
        let lightness = 0.60 - 0.10 * magnitude;
        hsla(hue, saturation, lightness, 1.0)
    }
}

/// Cartographic surface colors and opacities for the GPU map canvas.
#[derive(Debug, Clone, Copy)]
pub struct MapPalette {
    pub canvas_bg: Hsla,
    pub grid_line: Hsla,
    pub neighborhood_label: Hsla,
    pub spoke_alpha: f32,
    pub selected_spoke_alpha: f32,
    pub dimmed_spoke_alpha: f32,
    pub hull_fill_alpha: f32,
    pub hull_border_alpha: f32,
    pub selected_hull_fill_alpha: f32,
    pub selected_hull_border_alpha: f32,
    pub dimmed_hull_alpha: f32,
    pub hub_halo: Hsla,
    pub hub_core_ring: Hsla,
    pub station_outline: Hsla,
    pub unsolved_station: Hsla,
    pub tooltip_bg: Hsla,
    pub tooltip_fg: Hsla,
    pub tooltip_muted_fg: Hsla,
    pub tooltip_border: Hsla,
    pub scale_bar_fg: Hsla,
    pub scale_bar_bg: Hsla,
    pub scale_bar_border: Hsla,
}

impl MapPalette {
    /// Builds either the dark or light cartographic surface palette.
    #[must_use]
    pub const fn for_dark(is_dark: bool) -> Self {
        if is_dark {
            Self {
                canvas_bg: hsla(0.61, 0.24, 0.08, 1.0),
                grid_line: hsla(0.60, 0.18, 0.24, 0.28),
                neighborhood_label: hsla(0.60, 0.14, 0.68, 0.42),
                spoke_alpha: 0.42,
                selected_spoke_alpha: 0.88,
                dimmed_spoke_alpha: 0.12,
                hull_fill_alpha: 0.14,
                hull_border_alpha: 0.55,
                selected_hull_fill_alpha: 0.26,
                selected_hull_border_alpha: 0.95,
                dimmed_hull_alpha: 0.05,
                hub_halo: hsla(0.0, 0.0, 1.0, 0.22),
                hub_core_ring: hsla(0.61, 0.24, 0.08, 0.95),
                station_outline: hsla(0.61, 0.24, 0.08, 0.85),
                unsolved_station: hsla(0.56, 0.65, 0.58, 0.92),
                tooltip_bg: hsla(0.61, 0.26, 0.12, 0.95),
                tooltip_fg: hsla(0.60, 0.12, 0.95, 1.0),
                tooltip_muted_fg: hsla(0.60, 0.12, 0.72, 1.0),
                tooltip_border: hsla(0.60, 0.22, 0.34, 0.90),
                scale_bar_fg: hsla(0.60, 0.12, 0.88, 0.92),
                scale_bar_bg: hsla(0.61, 0.24, 0.11, 0.82),
                scale_bar_border: hsla(0.60, 0.18, 0.32, 0.75),
            }
        } else {
            Self {
                canvas_bg: hsla(0.58, 0.20, 0.96, 1.0),
                grid_line: hsla(0.60, 0.16, 0.76, 0.45),
                neighborhood_label: hsla(0.60, 0.16, 0.32, 0.48),
                spoke_alpha: 0.45,
                selected_spoke_alpha: 0.90,
                dimmed_spoke_alpha: 0.14,
                hull_fill_alpha: 0.13,
                hull_border_alpha: 0.62,
                selected_hull_fill_alpha: 0.24,
                selected_hull_border_alpha: 0.95,
                dimmed_hull_alpha: 0.05,
                hub_halo: hsla(0.60, 0.18, 0.15, 0.18),
                hub_core_ring: hsla(0.0, 0.0, 1.0, 0.95),
                station_outline: hsla(0.0, 0.0, 1.0, 0.90),
                unsolved_station: hsla(0.58, 0.68, 0.44, 0.92),
                tooltip_bg: hsla(0.0, 0.0, 1.0, 0.96),
                tooltip_fg: hsla(0.61, 0.24, 0.14, 1.0),
                tooltip_muted_fg: hsla(0.60, 0.12, 0.42, 1.0),
                tooltip_border: hsla(0.60, 0.16, 0.78, 0.95),
                scale_bar_fg: hsla(0.61, 0.24, 0.18, 0.92),
                scale_bar_bg: hsla(0.0, 0.0, 1.0, 0.86),
                scale_bar_border: hsla(0.60, 0.16, 0.76, 0.85),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_valid_hsla(color: Hsla) {
        assert!((0.0..=1.0).contains(&color.h));
        assert!((0.0..=1.0).contains(&color.s));
        assert!((0.0..=1.0).contains(&color.l));
        assert!((0.0..=1.0).contains(&color.a));
    }

    #[test]
    fn district_palette_supports_arbitrary_dynamic_k() {
        for k in [1_usize, 7, 15, 25, 100] {
            for idx in 0..k {
                let color = district_color(idx);
                assert_valid_hsla(color);
            }
        }
        // Wraps modulo palette length cleanly.
        assert_eq!(
            district_color(0),
            district_color(DISTRICT_PALETTE_HSL.len())
        );
        assert_eq!(
            district_color(3),
            district_color(3 + DISTRICT_PALETTE_HSL.len() * 4)
        );
    }

    #[test]
    fn priority_colors_are_distinct_and_valid() {
        let colors = [
            priority_color(PriorityTier::Tier1),
            priority_color(PriorityTier::Tier2),
            priority_color(PriorityTier::Tier3),
            priority_color(PriorityTier::Tier4),
        ];
        for color in colors {
            assert_valid_hsla(color);
        }
        for i in 0..colors.len() {
            for j in (i + 1)..colors.len() {
                assert_ne!(colors[i], colors[j]);
            }
        }
    }

    #[test]
    fn net_flow_colors_distinguish_surplus_zero_and_deficit() {
        let surplus = net_flow_color(NetFlow(42), 50);
        let neutral = net_flow_color(NetFlow(0), 50);
        let deficit = net_flow_color(NetFlow(-42), 50);
        let zero_max = net_flow_color(NetFlow(10), 0);
        let min_flow = net_flow_color(NetFlow(i32::MIN), i32::MAX);

        for color in [surplus, neutral, deficit, zero_max, min_flow] {
            assert_valid_hsla(color);
        }
        assert_ne!(surplus.h, deficit.h);
        assert_eq!(neutral, zero_max);
    }

    #[test]
    fn dark_and_light_palettes_have_distinct_surfaces() {
        let dark = MapPalette::for_dark(true);
        let light = MapPalette::for_dark(false);

        assert!(dark.canvas_bg.l < 0.25);
        assert!(light.canvas_bg.l > 0.75);
        assert!(dark.tooltip_fg.l > light.tooltip_fg.l);
    }
}
