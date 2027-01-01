use bss_domain::{District, PriorityTier, Station};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{
    canvas, div, point, px, quad, relative, AnyElement, App, BorderStyle, Bounds, Context, Font,
    FontWeight, Hsla, InteractiveElement as _, IntoElement, MouseButton, ParentElement as _,
    PathBuilder, Pixels, SharedString, StatefulInteractiveElement as _, Styled as _, TextAlign,
    TextRun, Window,
};

use crate::app::StudioApp;
use crate::state::{ConvergencePoint, LiveRunSnapshot};
use crate::theme::{district_color, priority_color, StudioSurface};

/// Renders the floating right Run Insights drawer, its `‹ Insights` reopen pill,
/// or `None` when idle or in Zen mode.
pub fn render_floating_insights(
    app: &StudioApp,
    _window: &mut Window,
    cx: &mut Context<StudioApp>,
) -> Option<AnyElement> {
    if app.zen_mode() {
        return None;
    }

    let surface = StudioSurface::for_dark(app.is_dark());
    let snap = app.latest_snapshot();

    if app.insights_open() && (snap.is_some() || app.selected_station().is_some()) {
        let stations = app
            .loaded_instance()
            .map_or(&[][..], |inst| inst.stations.as_ref().as_slice());

        return Some(
            v_flex()
                .id("floating-insights-drawer")
                .occlude()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .absolute()
                .top(px(68.0))
                .right(px(16.0))
                .bottom(px(70.0))
                .w(px(296.0))
                .p_3p5()
                .gap_3()
                .rounded_xl()
                .bg(surface.panel_bg)
                .border_1()
                .border_color(surface.panel_border)
                .shadow_lg()
                .overflow_hidden()
                .child(render_drawer_header(&surface, cx))
                .child(render_convergence_section(snap, &surface))
                .child(hairline_divider(&surface))
                .child(render_spotlight_section(app, snap, stations, &surface, cx))
                .child(hairline_divider(&surface))
                .child(render_districts_list(app, snap, &surface, cx))
                .into_any_element(),
        );
    }

    if snap.is_some() {
        let panel_hover = surface.panel_hover;
        return Some(
            div()
                .id("reopen-insights-pill")
                .occlude()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .absolute()
                .top(px(68.0))
                .right(px(16.0))
                .px_3()
                .py_1p5()
                .rounded_xl()
                .bg(surface.panel_bg)
                .border_1()
                .border_color(surface.panel_border)
                .shadow_lg()
                .cursor_pointer()
                .hover(move |s| s.bg(panel_hover))
                .on_click(cx.listener(|this, _event, _window, cx| {
                    this.set_insights_open(true, cx);
                }))
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(surface.text_primary)
                        .child("‹ Insights"),
                )
                .into_any_element(),
        );
    }

    None
}

fn hairline_divider(surface: &StudioSurface) -> impl IntoElement {
    div().h(px(1.0)).w_full().bg(surface.divider)
}

fn render_drawer_header(surface: &StudioSurface, cx: &mut Context<StudioApp>) -> impl IntoElement {
    let panel_hover = surface.panel_hover;
    let text_primary = surface.text_primary;

    h_flex()
        .flex_shrink_0()
        .justify_between()
        .items_center()
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(surface.text_primary)
                .child("Run Insights"),
        )
        .child(
            div()
                .id("close-insights-btn")
                .px_1p5()
                .py_0p5()
                .rounded_md()
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(surface.text_muted)
                .cursor_pointer()
                .hover(move |s| s.bg(panel_hover).text_color(text_primary))
                .on_click(cx.listener(|this, _event, _window, cx| {
                    this.set_insights_open(false, cx);
                }))
                .child("×"),
        )
}

fn render_convergence_section(
    snapshot: Option<&LiveRunSnapshot>,
    surface: &StudioSurface,
) -> impl IntoElement {
    let points: Vec<ConvergencePoint> = snapshot.map_or_default(|s| s.convergence.clone());
    let delta_label = match (points.first(), points.last()) {
        (Some(first), Some(last)) if first.best_distance_m > 0 => {
            format!(
                "{} m → {} m",
                format_thousands(first.best_distance_m),
                format_thousands(last.best_distance_m)
            )
        }
        _ => "Awaiting trace".to_string(),
    };
    let chart_surface = *surface;

    v_flex()
        .flex_shrink_0()
        .gap_1p5()
        .child(
            h_flex()
                .justify_between()
                .items_center()
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(surface.text_muted)
                        .child("CONVERGENCE"),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(surface.text_secondary)
                        .child(delta_label),
                ),
        )
        .child(
            div().h(px(108.0)).w_full().child(
                canvas(
                    move |_bounds, _window, _cx| (),
                    move |bounds, (), window, cx| {
                        paint_convergence_chart(bounds, &points, &chart_surface, window, cx);
                    },
                )
                .size_full(),
            ),
        )
}

fn paint_convergence_chart(
    bounds: Bounds<Pixels>,
    points: &[ConvergencePoint],
    surface: &StudioSurface,
    window: &mut Window,
    cx: &mut App,
) {
    let origin_x = f32::from(bounds.origin.x);
    let origin_y = f32::from(bounds.origin.y);
    let width = f32::from(bounds.size.width);
    let height = f32::from(bounds.size.height);
    if width < 40.0 || height < 40.0 {
        return;
    }

    let pad_l = 4.0;
    let pad_r = 4.0;
    let pad_t = 16.0;
    let pad_b = 16.0;
    let plot_w = (width - pad_l - pad_r).max(1.0);
    let plot_h = (height - pad_t - pad_b).max(1.0);

    for frac in [0.0_f32, 0.5, 1.0] {
        let y = origin_y + pad_t + plot_h * frac;
        let mut grid = PathBuilder::stroke(px(1.0));
        grid.move_to(point(px(origin_x + pad_l), px(y)));
        grid.line_to(point(px(origin_x + width - pad_r), px(y)));
        if let Ok(path) = grid.build() {
            window.paint_path(path, surface.divider);
        }
    }

    if points.is_empty() {
        paint_chart_text(
            "Waiting for solver iterations…",
            origin_x + width * 0.5 - 74.0,
            origin_y + height * 0.5 - 6.0,
            surface.text_muted,
            window,
            cx,
        );
        return;
    }

    paint_convergence_series(
        points, origin_x, origin_y, height, pad_l, pad_t, plot_w, plot_h, surface, window, cx,
    );
}

#[allow(
    clippy::too_many_arguments,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation
)]
fn paint_convergence_series(
    points: &[ConvergencePoint],
    origin_x: f32,
    origin_y: f32,
    height: f32,
    pad_l: f32,
    pad_t: f32,
    plot_w: f32,
    plot_h: f32,
    surface: &StudioSurface,
    window: &mut Window,
    cx: &mut App,
) {
    let min_val = points.iter().map(|p| p.best_distance_m).min().unwrap_or(0);
    let max_val = points.iter().map(|p| p.best_distance_m).max().unwrap_or(1);
    let span = (max_val.saturating_sub(min_val)).max(1) as f32;
    let max_iter = points.last().map_or(1, |p| p.iteration).max(1) as f32;

    let coords: Vec<(f32, f32, bool)> = points
        .iter()
        .map(|pt| {
            let x_frac = if points.len() == 1 {
                0.5
            } else {
                (pt.iteration as f32 / max_iter).clamp(0.0, 1.0)
            };
            let y_frac = if max_val == min_val {
                0.5
            } else {
                (pt.best_distance_m.saturating_sub(min_val) as f32 / span).clamp(0.0, 1.0)
            };
            let sx = origin_x + pad_l + x_frac * plot_w;
            let sy = origin_y + pad_t + (1.0 - y_frac) * plot_h;
            (sx, sy, pt.improved)
        })
        .collect();

    if coords.len() >= 2 {
        let base_y = origin_y + pad_t + plot_h;
        let mut area = PathBuilder::fill();
        area.move_to(point(px(coords[0].0), px(base_y)));
        for &(sx, sy, _) in &coords {
            area.line_to(point(px(sx), px(sy)));
        }
        if let Some(&(last_x, _, _)) = coords.last() {
            area.line_to(point(px(last_x), px(base_y)));
        }
        area.close();
        if let Ok(path) = area.build() {
            window.paint_path(path, surface.accent.alpha(0.16));
        }

        let mut stroke = PathBuilder::stroke(px(2.0));
        stroke.move_to(point(px(coords[0].0), px(coords[0].1)));
        for &(sx, sy, _) in &coords[1..] {
            stroke.line_to(point(px(sx), px(sy)));
        }
        if let Ok(path) = stroke.build() {
            window.paint_path(path, surface.accent);
        }
    }

    for &(sx, sy, improved) in &coords {
        let r = if improved { 3.0 } else { 1.8 };
        let dot_color = if improved {
            surface.accent
        } else {
            surface.accent.alpha(0.65)
        };
        window.paint_quad(quad(
            Bounds::from_corners(point(px(sx - r), px(sy - r)), point(px(sx + r), px(sy + r))),
            px(r),
            dot_color,
            px(0.0),
            Hsla::transparent_black(),
            BorderStyle::Solid,
        ));
    }

    paint_chart_text(
        &format!("{} m", format_thousands(max_val)),
        origin_x + pad_l,
        origin_y + 2.0,
        surface.text_muted,
        window,
        cx,
    );
    paint_chart_text(
        &format!("{} m", format_thousands(min_val)),
        origin_x + pad_l,
        origin_y + height - 13.0,
        surface.text_muted,
        window,
        cx,
    );
}

fn paint_chart_text(text: &str, x: f32, y: f32, color: Hsla, window: &mut Window, cx: &mut App) {
    let label: SharedString = text.to_string().into();
    let run = TextRun {
        len: label.len(),
        font: Font {
            weight: FontWeight::MEDIUM,
            ..Font::default()
        },
        color,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let shaped = window
        .text_system()
        .shape_line(label, px(10.0), &[run], None);
    let _ = shaped.paint(
        point(px(x), px(y)),
        px(12.0),
        TextAlign::Left,
        None,
        window,
        cx,
    );
}

fn render_spotlight_section(
    app: &StudioApp,
    snapshot: Option<&LiveRunSnapshot>,
    stations: &[Station],
    surface: &StudioSurface,
    cx: &mut Context<StudioApp>,
) -> impl IntoElement {
    if let (Some(sol), Some(d_idx)) = (snapshot.map(|s| &s.solution), app.selected_district()) {
        if let Some(district) = sol.districts.get(d_idx) {
            return render_district_spotlight(
                d_idx,
                district,
                app.params().balance_alpha,
                surface,
                cx,
            )
            .into_any_element();
        }
    }

    if let Some(st_idx) = app.selected_station() {
        if let Some(station) = stations.get(st_idx) {
            return render_station_spotlight(station, surface, cx).into_any_element();
        }
    }

    div()
        .flex_shrink_0()
        .py_1()
        .text_xs()
        .text_color(surface.text_muted)
        .child("Click any district or station to spotlight")
        .into_any_element()
}

fn render_district_spotlight(
    d_idx: usize,
    district: &District,
    target_alpha: f64,
    surface: &StudioSurface,
    cx: &mut Context<StudioApp>,
) -> impl IntoElement {
    let color = district_color(d_idx);
    let text_primary = surface.text_primary;

    v_flex()
        .flex_shrink_0()
        .gap_2()
        .child(
            h_flex()
                .justify_between()
                .items_center()
                .child(
                    h_flex()
                        .gap_1p5()
                        .items_center()
                        .child(div().size(px(9.0)).rounded_full().bg(color))
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::BOLD)
                                .text_color(surface.text_primary)
                                .child(format!(
                                    "District #{} · Hub #{}",
                                    d_idx + 1,
                                    district.hub_id.0
                                )),
                        ),
                )
                .child(
                    div()
                        .id("clear-spotlight-btn")
                        .text_xs()
                        .text_color(surface.text_muted)
                        .cursor_pointer()
                        .hover(move |s| s.text_color(text_primary))
                        .on_click(cx.listener(|this, _event, _window, cx| {
                            this.clear_selection(cx);
                        }))
                        .child("Clear"),
                ),
        )
        .child(
            h_flex()
                .justify_between()
                .child(mini_stat(
                    "Stations",
                    &format!("{}", district.station_count()),
                    surface,
                ))
                .child(mini_stat(
                    "Net Flow",
                    &format!("{}", district.net_flow),
                    surface,
                ))
                .child(mini_stat(
                    "Max Radius",
                    &format!("{} m", district.max_radius.0),
                    surface,
                )),
        )
        .child(render_balance_meter(district, target_alpha, surface))
        .child(render_tier_proportion_bar(district, surface))
}

#[allow(clippy::cast_possible_truncation)]
fn render_balance_meter(
    district: &District,
    target_alpha: f64,
    surface: &StudioSurface,
) -> impl IntoElement {
    let ratio = if district.total_flow > 0 {
        f64::from(district.net_flow.0.abs()) / f64::from(district.total_flow)
    } else {
        0.0
    };
    let ratio_ok = ratio <= target_alpha + 1e-6;
    let meter_fill = ((ratio / target_alpha.max(0.01)) as f32).clamp(0.0, 1.0);
    let bar_color = if ratio_ok {
        surface.accent
    } else {
        surface.danger
    };

    v_flex()
        .gap_1()
        .child(
            h_flex()
                .justify_between()
                .items_center()
                .child(
                    div()
                        .text_xs()
                        .text_color(surface.text_muted)
                        .child("Balance vs α"),
                )
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(bar_color)
                        .child(format!("{ratio:.3} / {target_alpha:.2}")),
                ),
        )
        .child(
            div()
                .h(px(4.0))
                .w_full()
                .rounded_full()
                .bg(surface.divider)
                .overflow_hidden()
                .child(
                    div()
                        .h_full()
                        .w(relative(meter_fill))
                        .rounded_full()
                        .bg(bar_color),
                ),
        )
}

#[allow(clippy::cast_precision_loss)]
fn render_tier_proportion_bar(district: &District, surface: &StudioSurface) -> impl IntoElement {
    let total = district.station_count().max(1) as f32;
    let tiers = [
        (PriorityTier::Tier1, "T1", district.priority_distribution[0]),
        (PriorityTier::Tier2, "T2", district.priority_distribution[1]),
        (PriorityTier::Tier3, "T3", district.priority_distribution[2]),
        (PriorityTier::Tier4, "T4", district.priority_distribution[3]),
    ];

    let mut bar = h_flex()
        .h(px(6.0))
        .w_full()
        .rounded_full()
        .overflow_hidden()
        .bg(surface.divider);

    let mut legend = h_flex().justify_between().items_center();

    for (tier, label, count) in tiers {
        if count > 0 {
            let pct = (count as f32 / total).clamp(0.0, 1.0);
            bar = bar.child(div().h_full().w(relative(pct)).bg(priority_color(tier)));
        }
        legend = legend.child(
            h_flex()
                .gap_1()
                .items_center()
                .child(div().size(px(6.0)).rounded_full().bg(priority_color(tier)))
                .child(
                    div()
                        .text_xs()
                        .text_color(surface.text_muted)
                        .child(format!("{label} {count}")),
                ),
        );
    }

    v_flex().gap_1().child(bar).child(legend)
}

fn render_station_spotlight(
    station: &Station,
    surface: &StudioSurface,
    cx: &mut Context<StudioApp>,
) -> impl IntoElement {
    let text_primary = surface.text_primary;

    v_flex()
        .flex_shrink_0()
        .gap_1p5()
        .child(
            h_flex()
                .justify_between()
                .items_center()
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::BOLD)
                        .text_color(surface.text_primary)
                        .child(format!(
                            "Station #{} · {:?}",
                            station.id.0, station.priority
                        )),
                )
                .child(
                    div()
                        .id("clear-station-spotlight-btn")
                        .text_xs()
                        .text_color(surface.text_muted)
                        .cursor_pointer()
                        .hover(move |s| s.text_color(text_primary))
                        .on_click(cx.listener(|this, _event, _window, cx| {
                            this.clear_selection(cx);
                        }))
                        .child("Clear"),
                ),
        )
        .child(
            h_flex()
                .justify_between()
                .child(mini_stat(
                    "Returns r+",
                    &format!("{}", station.r_plus),
                    surface,
                ))
                .child(mini_stat(
                    "Pickups r-",
                    &format!("{}", station.r_minus),
                    surface,
                ))
                .child(mini_stat(
                    "Net Flow",
                    &format!("{}", station.net_flow()),
                    surface,
                )),
        )
        .child(
            div()
                .text_xs()
                .text_color(surface.text_muted)
                .child(format!("Coords: {:.4}, {:.4}", station.lat, station.lon)),
        )
}

fn mini_stat(label: &str, value: &str, surface: &StudioSurface) -> impl IntoElement {
    v_flex()
        .gap_0p5()
        .child(
            div()
                .text_xs()
                .text_color(surface.text_muted)
                .child(label.to_string()),
        )
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(surface.text_primary)
                .child(value.to_string()),
        )
}

fn render_districts_list(
    app: &StudioApp,
    snapshot: Option<&LiveRunSnapshot>,
    surface: &StudioSurface,
    cx: &mut Context<StudioApp>,
) -> impl IntoElement {
    let selected = app.selected_district();
    let target_alpha = app.params().balance_alpha;

    let mut body = v_flex().gap_0p5();
    if let Some(sol) = snapshot.map(|s| &s.solution) {
        for (d_idx, district) in sol.districts.iter().enumerate() {
            body = body.child(render_district_row(
                d_idx,
                district,
                selected == Some(d_idx),
                target_alpha,
                surface,
                cx,
            ));
        }
    } else {
        body = body.child(
            div()
                .py_2()
                .text_xs()
                .text_color(surface.text_muted)
                .child("District breakdown appears once solved."),
        );
    }

    let count_label = snapshot.map_or(0, |s| s.solution.districts.len());

    v_flex()
        .flex_1()
        .min_h_0()
        .gap_1p5()
        .child(
            h_flex()
                .justify_between()
                .items_center()
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(surface.text_muted)
                        .child(format!("DISTRICTS ({count_label})")),
                )
                .children(selected.map(|_| {
                    div()
                        .id("show-all-districts")
                        .text_xs()
                        .text_color(surface.accent)
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _event, _window, cx| {
                            this.select_district(None, cx);
                        }))
                        .child("Show All")
                })),
        )
        .child(
            v_flex()
                .flex_1()
                .min_h_0()
                .overflow_y_scrollbar()
                .id("districts-scroll-list")
                .child(body),
        )
}

fn render_district_row(
    d_idx: usize,
    district: &District,
    is_selected: bool,
    target_alpha: f64,
    surface: &StudioSurface,
    cx: &mut Context<StudioApp>,
) -> impl IntoElement {
    let color = district_color(d_idx);
    let panel_hover = surface.panel_hover;
    let ratio = if district.total_flow > 0 {
        f64::from(district.net_flow.0.abs()) / f64::from(district.total_flow)
    } else {
        0.0
    };
    let ratio_color = if ratio <= target_alpha + 1e-6 {
        surface.text_secondary
    } else {
        surface.danger
    };
    let km = f64::from(district.max_radius.0) / 1000.0;

    let mut row = h_flex()
        .id(("district-row", d_idx))
        .px_2()
        .py_1p5()
        .rounded_lg()
        .justify_between()
        .items_center()
        .cursor_pointer()
        .on_click(cx.listener(move |this, _event, _window, cx| {
            let next = if this.selected_district() == Some(d_idx) {
                None
            } else {
                Some(d_idx)
            };
            this.select_district(next, cx);
        }));

    if is_selected {
        row = row.bg(surface.accent_soft);
    } else {
        row = row.hover(move |s| s.bg(panel_hover));
    }

    row.child(
        h_flex()
            .gap_1p5()
            .items_center()
            .child(div().size(px(8.0)).rounded_full().bg(color))
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(surface.text_primary)
                    .child(format!("D{} · #{}", d_idx + 1, district.hub_id.0)),
            ),
    )
    .child(
        h_flex()
            .gap_2()
            .items_center()
            .child(
                div()
                    .text_xs()
                    .text_color(surface.text_muted)
                    .child(format!("{} st", district.station_count())),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(ratio_color)
                    .child(format!("α {ratio:.2}")),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(surface.text_muted)
                    .child(format!("{km:.1} km")),
            ),
    )
}

pub(crate) fn format_thousands(value: u32) -> String {
    let raw = value.to_string();
    let mut out = String::with_capacity(raw.len() + raw.len() / 3);
    for (idx, ch) in raw.chars().rev().enumerate() {
        if idx > 0 && idx % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out.chars().rev().collect()
}

pub(crate) fn truncate_label(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    let prefix: String = text.chars().take(max_chars.saturating_sub(3)).collect();
    format!("{prefix}...")
}
