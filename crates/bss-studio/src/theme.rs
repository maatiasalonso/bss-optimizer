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

/// Curated mineral and jewel editorial 15-color palette (H, S, L) with
/// balanced saturation (`0.68..=0.80`) and luminance (`0.50..=0.62`), ordered
/// so consecutive district indices are perceptually distinct on both dark and
/// light cartographic backgrounds.
const DISTRICT_PALETTE_HSL: [(f32, f32, f32); 15] = [
    (0.53, 0.74, 0.54), // Cerulean Teal
    (0.04, 0.78, 0.58), // Terracotta Coral
    (0.41, 0.70, 0.50), // Malachite Jade
    (0.74, 0.72, 0.60), // Amethyst Orchid
    (0.11, 0.78, 0.54), // Amber Ochre
    (0.91, 0.72, 0.58), // Tourmaline Rose
    (0.60, 0.76, 0.58), // Sapphire Cobalt
    (0.27, 0.68, 0.52), // Peridot Moss
    (0.98, 0.76, 0.57), // Garnet Crimson
    (0.47, 0.72, 0.50), // Aquamarine
    (0.82, 0.68, 0.60), // Tanzanite Plum
    (0.16, 0.76, 0.52), // Citrine Gold
    (0.66, 0.72, 0.60), // Lapis Periwinkle
    (0.34, 0.68, 0.52), // Aventurine Mint
    (0.95, 0.74, 0.56), // Ruby Spinel
];

/// Floating glass and brand accent design tokens for the BSS Studio shell.
#[derive(Debug, Clone, Copy)]
pub struct StudioSurface {
    pub canvas_bg: Hsla,
    pub panel_bg: Hsla,
    pub panel_subtle: Hsla,
    pub panel_hover: Hsla,
    pub panel_border: Hsla,
    pub divider: Hsla,
    pub accent: Hsla,
    pub accent_hover: Hsla,
    pub accent_fg: Hsla,
    pub accent_soft: Hsla,
    pub accent_border: Hsla,
    pub danger: Hsla,
    pub danger_soft: Hsla,
    pub warning: Hsla,
    pub chart_original: Hsla,
    pub chart_cells: Hsla,
    pub chart_free: Hsla,
    pub text_primary: Hsla,
    pub text_secondary: Hsla,
    pub text_muted: Hsla,
}

impl StudioSurface {
    /// Returns the floating-glass surface palette for dark (obsidian-midnight)
    /// or light (warm editorial alabaster) mode.
    #[must_use]
    pub const fn for_dark(is_dark: bool) -> Self {
        if is_dark {
            Self {
                canvas_bg: hsla(0.62, 0.28, 0.055, 1.0),
                panel_bg: hsla(0.62, 0.24, 0.095, 0.90),
                panel_subtle: hsla(0.62, 0.20, 0.14, 0.72),
                panel_hover: hsla(0.62, 0.20, 0.18, 0.82),
                panel_border: hsla(0.60, 0.20, 0.56, 0.18),
                divider: hsla(0.60, 0.18, 0.56, 0.10),
                accent: hsla(0.45, 0.82, 0.46, 1.0),
                accent_hover: hsla(0.45, 0.84, 0.52, 1.0),
                accent_fg: hsla(0.62, 0.30, 0.07, 1.0),
                accent_soft: hsla(0.45, 0.82, 0.46, 0.14),
                accent_border: hsla(0.45, 0.82, 0.48, 0.42),
                danger: hsla(0.98, 0.78, 0.58, 1.0),
                danger_soft: hsla(0.98, 0.78, 0.58, 0.16),
                warning: hsla(0.10, 0.86, 0.56, 1.0),
                chart_original: hsla(0.10, 0.82, 0.58, 1.0),
                chart_cells: hsla(0.55, 0.78, 0.58, 1.0),
                chart_free: hsla(0.44, 0.76, 0.50, 1.0),
                text_primary: hsla(0.60, 0.12, 0.95, 1.0),
                text_secondary: hsla(0.60, 0.12, 0.72, 1.0),
                text_muted: hsla(0.60, 0.10, 0.52, 1.0),
            }
        } else {
            Self {
                canvas_bg: hsla(0.60, 0.14, 0.97, 1.0),
                panel_bg: hsla(0.0, 0.0, 1.0, 0.92),
                panel_subtle: hsla(0.60, 0.14, 0.94, 0.85),
                panel_hover: hsla(0.60, 0.14, 0.90, 0.90),
                panel_border: hsla(0.60, 0.14, 0.65, 0.35),
                divider: hsla(0.60, 0.14, 0.58, 0.18),
                accent: hsla(0.46, 0.82, 0.34, 1.0),
                accent_hover: hsla(0.46, 0.84, 0.29, 1.0),
                accent_fg: hsla(0.0, 0.0, 1.0, 1.0),
                accent_soft: hsla(0.46, 0.82, 0.34, 0.14),
                accent_border: hsla(0.46, 0.82, 0.34, 0.42),
                danger: hsla(0.98, 0.76, 0.46, 1.0),
                danger_soft: hsla(0.98, 0.76, 0.46, 0.16),
                warning: hsla(0.09, 0.84, 0.44, 1.0),
                chart_original: hsla(0.09, 0.80, 0.46, 1.0),
                chart_cells: hsla(0.56, 0.76, 0.44, 1.0),
                chart_free: hsla(0.45, 0.78, 0.38, 1.0),
                text_primary: hsla(0.62, 0.24, 0.13, 1.0),
                text_secondary: hsla(0.61, 0.14, 0.38, 1.0),
                text_muted: hsla(0.60, 0.10, 0.54, 1.0),
            }
        }
    }
}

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
    pub label_pill_bg: Hsla,
    pub label_pill_border: Hsla,
    pub idle_station_glow: Hsla,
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
        let surface = StudioSurface::for_dark(is_dark);
        if is_dark {
            Self {
                canvas_bg: surface.canvas_bg,
                grid_line: hsla(0.60, 0.18, 0.42, 0.08),
                neighborhood_label: hsla(0.60, 0.14, 0.88, 0.82),
                label_pill_bg: hsla(0.62, 0.28, 0.055, 0.76),
                label_pill_border: hsla(0.60, 0.20, 0.56, 0.22),
                idle_station_glow: hsla(0.46, 0.82, 0.52, 0.28),
                spoke_alpha: 0.26,
                selected_spoke_alpha: 0.88,
                dimmed_spoke_alpha: 0.06,
                hull_fill_alpha: 0.13,
                hull_border_alpha: 0.52,
                selected_hull_fill_alpha: 0.26,
                selected_hull_border_alpha: 0.95,
                dimmed_hull_alpha: 0.03,
                hub_halo: hsla(0.0, 0.0, 1.0, 0.22),
                hub_core_ring: hsla(0.62, 0.28, 0.055, 0.96),
                station_outline: hsla(0.62, 0.28, 0.055, 0.88),
                unsolved_station: hsla(0.48, 0.74, 0.52, 0.92),
                tooltip_bg: surface.panel_bg,
                tooltip_fg: surface.text_primary,
                tooltip_muted_fg: surface.text_secondary,
                tooltip_border: surface.panel_border,
                scale_bar_fg: hsla(0.60, 0.12, 0.86, 0.88),
                scale_bar_bg: surface.panel_bg,
                scale_bar_border: surface.panel_border,
            }
        } else {
            Self {
                canvas_bg: surface.canvas_bg,
                grid_line: hsla(0.60, 0.14, 0.62, 0.18),
                neighborhood_label: hsla(0.62, 0.22, 0.20, 0.78),
                label_pill_bg: hsla(0.0, 0.0, 1.0, 0.84),
                label_pill_border: hsla(0.60, 0.14, 0.65, 0.30),
                idle_station_glow: hsla(0.47, 0.78, 0.42, 0.22),
                spoke_alpha: 0.30,
                selected_spoke_alpha: 0.88,
                dimmed_spoke_alpha: 0.06,
                hull_fill_alpha: 0.12,
                hull_border_alpha: 0.58,
                selected_hull_fill_alpha: 0.24,
                selected_hull_border_alpha: 0.95,
                dimmed_hull_alpha: 0.03,
                hub_halo: hsla(0.60, 0.18, 0.15, 0.18),
                hub_core_ring: hsla(0.0, 0.0, 1.0, 0.96),
                station_outline: hsla(0.0, 0.0, 1.0, 0.92),
                unsolved_station: hsla(0.50, 0.72, 0.40, 0.92),
                tooltip_bg: surface.panel_bg,
                tooltip_fg: surface.text_primary,
                tooltip_muted_fg: surface.text_secondary,
                tooltip_border: surface.panel_border,
                scale_bar_fg: hsla(0.62, 0.20, 0.24, 0.88),
                scale_bar_bg: surface.panel_bg,
                scale_bar_border: surface.panel_border,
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
                assert!((0.68..=0.80).contains(&color.s));
                assert!((0.50..=0.62).contains(&color.l));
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
        assert_eq!(dark.canvas_bg, StudioSurface::for_dark(true).canvas_bg);
        assert_eq!(light.canvas_bg, StudioSurface::for_dark(false).canvas_bg);
    }

    #[test]
    fn studio_surface_contrast_and_accent_invariants() {
        let dark = StudioSurface::for_dark(true);
        let light = StudioSurface::for_dark(false);

        for surface in [dark, light] {
            for color in [
                surface.canvas_bg,
                surface.panel_bg,
                surface.panel_subtle,
                surface.panel_hover,
                surface.panel_border,
                surface.divider,
                surface.accent,
                surface.accent_hover,
                surface.accent_fg,
                surface.accent_soft,
                surface.accent_border,
                surface.danger,
                surface.danger_soft,
                surface.warning,
                surface.chart_original,
                surface.chart_cells,
                surface.chart_free,
                surface.text_primary,
                surface.text_secondary,
                surface.text_muted,
            ] {
                assert_valid_hsla(color);
            }
            // Chart series must remain clearly separated in hue.
            assert_ne!(surface.chart_original.h, surface.chart_cells.h);
            assert_ne!(surface.chart_cells.h, surface.chart_free.h);
            assert_ne!(surface.chart_original.h, surface.chart_free.h);
            // Accent soft and border tints preserve expected alpha hierarchy.
            assert!(surface.accent_soft.a < surface.accent_border.a);
            assert!(surface.accent_border.a < surface.accent.a);
        }

        // Dark mode: light text on obsidian canvas, dark ink on luminous emerald CTA.
        assert!(dark.text_primary.l > dark.text_secondary.l);
        assert!(dark.text_secondary.l > dark.text_muted.l);
        assert!(dark.text_primary.l - dark.canvas_bg.l > 0.70);
        assert!(dark.accent.l - dark.accent_fg.l > 0.30);

        // Light mode: dark ink on alabaster canvas, crisp white on deep emerald CTA.
        assert!(light.text_primary.l < light.text_secondary.l);
        assert!(light.text_secondary.l < light.text_muted.l);
        assert!(light.canvas_bg.l - light.text_primary.l > 0.70);
        assert!(light.accent_fg.l - light.accent.l > 0.55);
    }
}
