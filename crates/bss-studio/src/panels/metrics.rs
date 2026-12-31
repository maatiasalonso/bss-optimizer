use bss_domain::{District, Station};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{h_flex, v_flex, ActiveTheme as _};
use gpui_kit::{
    canvas, div, point, px, quad, App, BorderStyle, Bounds, Context, Font, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, ParentElement as _, PathBuilder, Pixels, SharedString,
    StatefulInteractiveElement as _, Styled as _, TextAlign, TextRun, Window,
};

use crate::app::StudioApp;
use crate::state::{ConvergencePoint, LiveRunSnapshot, SolverStatus};
use crate::theme::{district_color, priority_color};

struct KpiSummary {
    dist_val: String,
    dist_sub: String,
    imp_val: String,
    imp_sub: String,
    imp_accent: Option<Hsla>,
    rad_val: String,
    rad_sub: String,
    feas_val: String,
    feas_sub: String,
    feas_accent: Option<Hsla>,
    prog_val: String,
    prog_sub: String,
    prog_accent: Option<Hsla>,
}

#[allow(clippy::cast_precision_loss)]
fn compute_kpi_summary(app: &StudioApp, cx: &Context<StudioApp>) -> KpiSummary {
    let theme = cx.theme();
    let snap = app.latest_snapshot();

    let (dist_val, dist_sub) = if let Some(s) = snap {
        (
            format_thousands(s.best_objective.0) + " m",
            format!("Initial: {} m", format_thousands(s.initial_objective.0)),
        )
    } else {
        let station_count = app.loaded_instance().map_or(0, |inst| inst.stations.len());
        ("--".to_string(), format!("{station_count} stations loaded"))
    };

    let (imp_val, imp_sub, imp_accent) = match snap {
        Some(s) if s.initial_objective.0 > 0 => {
            let saved = s.initial_objective.0.saturating_sub(s.best_objective.0);
            let pct = (f64::from(saved) / f64::from(s.initial_objective.0)) * 100.0;
            let sign = if saved > 0 { "-" } else { "" };
            (
                format!("{sign}{pct:.1}%"),
                format!(
                    "{} improvements ({} m saved)",
                    s.num_improvements,
                    format_thousands(saved)
                ),
                (saved > 0).then_some(theme.success),
            )
        }
        _ => ("--".to_string(), "Awaiting solve".to_string(), None),
    };

    let (rad_val, rad_sub) = if let Some(s) = snap {
        (
            format!(
                "{:.0} / {} m",
                s.solution.avg_radius, s.solution.max_radius.0
            ),
            format!("{} districts", s.solution.districts.len()),
        )
    } else {
        (
            "-- / --".to_string(),
            format!("K = {}", app.params().num_clusters),
        )
    };

    let (feas_val, feas_sub, feas_accent) = match snap {
        Some(s) if s.is_final => {
            if s.violations.is_empty() {
                (
                    "Feasible".to_string(),
                    "0 constraint violations".to_string(),
                    Some(theme.success),
                )
            } else {
                (
                    format!("{} Violations", s.violations.len()),
                    s.violations[0].to_string(),
                    Some(theme.danger),
                )
            }
        }
        Some(_) => (
            "Solving...".to_string(),
            "Final check on completion".to_string(),
            Some(theme.warning),
        ),
        None => ("Ready".to_string(), "α, β, reachability".to_string(), None),
    };

    let (prog_val, prog_sub, prog_accent) = format_progress_kpi(app.solver_status(), snap, cx);

    KpiSummary {
        dist_val,
        dist_sub,
        imp_val,
        imp_sub,
        imp_accent,
        rad_val,
        rad_sub,
        feas_val,
        feas_sub,
        feas_accent,
        prog_val,
        prog_sub,
        prog_accent,
    }
}

#[allow(clippy::cast_precision_loss)]
fn format_progress_kpi(
    status: &SolverStatus,
    snap: Option<&LiveRunSnapshot>,
    cx: &Context<StudioApp>,
) -> (String, String, Option<Hsla>) {
    let theme = cx.theme();
    match status {
        SolverStatus::Idle => (
            "Idle".to_string(),
            "Click Run Optimization".to_string(),
            None,
        ),
        SolverStatus::Loading => (
            "Loading".to_string(),
            "Parsing instance & matrix".to_string(),
            Some(theme.warning),
        ),
        SolverStatus::Running {
            iteration,
            max_iterations,
            ..
        } => {
            let elapsed = snap.map_or(0, |s| s.elapsed_ms);
            (
                format!("Iter {iteration} / {max_iterations}"),
                format!("Elapsed {:.1}s", elapsed as f64 / 1000.0),
                Some(theme.primary),
            )
        }
        SolverStatus::Completed {
            elapsed_ms,
            improvements,
        } => (
            format!("{:.2}s", *elapsed_ms as f64 / 1000.0),
            format!("Completed • {improvements} improvements"),
            Some(theme.success),
        ),
        SolverStatus::Cancelled { elapsed_ms } => (
            "Stopped".to_string(),
            format!("Halted at {:.2}s", *elapsed_ms as f64 / 1000.0),
            Some(theme.warning),
        ),
        SolverStatus::Error(err) => (
            "Error".to_string(),
            truncate_label(err, 36),
            Some(theme.danger),
        ),
    }
}

/// Renders the 5-card KPI strip across the top of the Live Studio workspace.
pub fn render_kpi_strip(
    app: &StudioApp,
    _window: &mut Window,
    cx: &mut Context<StudioApp>,
) -> impl IntoElement {
    let theme = cx.theme();
    let kpi = compute_kpi_summary(app, cx);

    h_flex()
        .w_full()
        .px_3()
        .py_2p5()
        .gap_2p5()
        .bg(theme.background)
        .border_b_1()
        .border_color(theme.border)
        .child(kpi_card(
            "Total Distance",
            &kpi.dist_val,
            &kpi.dist_sub,
            None,
            cx,
        ))
        .child(kpi_card(
            "Improvement",
            &kpi.imp_val,
            &kpi.imp_sub,
            kpi.imp_accent,
            cx,
        ))
        .child(kpi_card(
            "Avg / Max Radius",
            &kpi.rad_val,
            &kpi.rad_sub,
            None,
            cx,
        ))
        .child(kpi_card(
            "Constraint Check",
            &kpi.feas_val,
            &kpi.feas_sub,
            kpi.feas_accent,
            cx,
        ))
        .child(kpi_card(
            "Progress / Elapsed",
            &kpi.prog_val,
            &kpi.prog_sub,
            kpi.prog_accent,
            cx,
        ))
}

fn kpi_card(
    title: &str,
    value: &str,
    subtitle: &str,
    accent: Option<Hsla>,
    cx: &Context<StudioApp>,
) -> impl IntoElement {
    let theme = cx.theme();
    let value_color = accent.unwrap_or(theme.foreground);

    v_flex()
        .flex_1()
        .min_w_0()
        .px_3()
        .py_2()
        .rounded_md()
        .bg(theme.secondary.alpha(0.35))
        .border_1()
        .border_color(accent.map_or(theme.border, |c| c.alpha(0.45)))
        .gap_0p5()
        .child(
            div()
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(title.to_string()),
        )
        .child(
            div()
                .text_base()
                .font_weight(FontWeight::BOLD)
                .text_color(value_color)
                .child(value.to_string()),
        )
        .child(
            div()
                .text_xs()
                .text_color(theme.muted_foreground)
                .truncate()
                .child(subtitle.to_string()),
        )
}

/// Renders the right inspector panel (~326px): convergence chart, selected
/// district/station details, and scrollable K-district directory.
pub fn render_inspector_panel(
    app: &StudioApp,
    _window: &mut Window,
    cx: &mut Context<StudioApp>,
) -> impl IntoElement {
    let theme = cx.theme();
    let snap = app.latest_snapshot();
    let stations = app
        .loaded_instance()
        .map_or(&[][..], |inst| inst.stations.as_ref().as_slice());

    v_flex()
        .w(px(326.0))
        .h_full()
        .min_h_0()
        .flex_shrink_0()
        .overflow_hidden()
        .bg(theme.sidebar)
        .border_l_1()
        .border_color(theme.sidebar_border)
        .p_3()
        .gap_3()
        .child(render_convergence_card(snap, cx))
        .child(render_selection_inspector(app, snap, stations, cx))
        .child(render_districts_list(app, snap, cx))
}

fn render_convergence_card(
    snapshot: Option<&LiveRunSnapshot>,
    cx: &Context<StudioApp>,
) -> impl IntoElement {
    let theme = cx.theme();
    let points: Vec<ConvergencePoint> = snapshot.map_or_default(|s| s.convergence.clone());
    let is_dark = theme.is_dark();
    let line_color = theme.primary;
    let improve_color = theme.success;
    let muted_fg = theme.muted_foreground;
    let grid_color = theme.border.alpha(0.6);
    let card_bg = theme.secondary.alpha(0.28);

    let header_delta = match (points.first(), points.last()) {
        (Some(first), Some(last)) if first.best_distance_m > 0 => {
            format!(
                "{} -> {} m",
                format_thousands(first.best_distance_m),
                format_thousands(last.best_distance_m)
            )
        }
        _ => "No trace yet".to_string(),
    };

    v_flex()
        .flex_shrink_0()
        .p_2p5()
        .rounded_md()
        .bg(card_bg)
        .border_1()
        .border_color(theme.border)
        .gap_2()
        .child(
            h_flex()
                .justify_between()
                .items_center()
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.foreground)
                        .child("Live Convergence"),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child(header_delta),
                ),
        )
        .child(
            div()
                .h(px(148.0))
                .w_full()
                .rounded_sm()
                .bg(if is_dark {
                    theme.background.alpha(0.65)
                } else {
                    theme.background
                })
                .child(
                    canvas(
                        move |_bounds, _window, _cx| (),
                        move |bounds, (), window, cx| {
                            paint_convergence_chart(
                                bounds,
                                &points,
                                line_color,
                                improve_color,
                                muted_fg,
                                grid_color,
                                window,
                                cx,
                            );
                        },
                    )
                    .size_full(),
                ),
        )
}

#[allow(clippy::too_many_arguments)]
fn paint_convergence_chart(
    bounds: Bounds<Pixels>,
    points: &[ConvergencePoint],
    line_color: Hsla,
    improve_color: Hsla,
    label_color: Hsla,
    grid_color: Hsla,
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

    let pad_l = 10.0;
    let pad_r = 10.0;
    let pad_t = 18.0;
    let pad_b = 18.0;
    let plot_w = (width - pad_l - pad_r).max(1.0);
    let plot_h = (height - pad_t - pad_b).max(1.0);

    for frac in [0.0_f32, 0.5, 1.0] {
        let y = origin_y + pad_t + plot_h * frac;
        let mut grid = PathBuilder::stroke(px(1.0));
        grid.move_to(point(px(origin_x + pad_l), px(y)));
        grid.line_to(point(px(origin_x + width - pad_r), px(y)));
        if let Ok(path) = grid.build() {
            window.paint_path(path, grid_color);
        }
    }

    if points.is_empty() {
        paint_chart_text(
            "Run optimizer to trace VNS iterations",
            origin_x + width * 0.5 - 96.0,
            origin_y + height * 0.5 - 7.0,
            label_color,
            window,
            cx,
        );
        return;
    }

    paint_convergence_series(
        points,
        origin_x,
        origin_y,
        height,
        pad_l,
        pad_t,
        plot_w,
        plot_h,
        line_color,
        improve_color,
        label_color,
        window,
        cx,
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
    line_color: Hsla,
    improve_color: Hsla,
    label_color: Hsla,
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
            window.paint_path(path, line_color.alpha(0.16));
        }

        let mut stroke = PathBuilder::stroke(px(2.0));
        stroke.move_to(point(px(coords[0].0), px(coords[0].1)));
        for &(sx, sy, _) in &coords[1..] {
            stroke.line_to(point(px(sx), px(sy)));
        }
        if let Ok(path) = stroke.build() {
            window.paint_path(path, line_color);
        }
    }

    for &(sx, sy, improved) in &coords {
        let r = if improved { 3.2 } else { 2.0 };
        let dot_color = if improved { improve_color } else { line_color };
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
        origin_y + 3.0,
        label_color,
        window,
        cx,
    );
    paint_chart_text(
        &format!("{} m", format_thousands(min_val)),
        origin_x + pad_l,
        origin_y + height - 15.0,
        label_color,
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

fn render_selection_inspector(
    app: &StudioApp,
    snapshot: Option<&LiveRunSnapshot>,
    stations: &[Station],
    cx: &mut Context<StudioApp>,
) -> impl IntoElement {
    let theme = cx.theme();
    let card = v_flex()
        .flex_shrink_0()
        .p_2p5()
        .rounded_md()
        .bg(theme.secondary.alpha(0.28))
        .border_1()
        .border_color(theme.border)
        .gap_2();

    if let (Some(sol), Some(d_idx)) = (snapshot.map(|s| &s.solution), app.selected_district()) {
        if let Some(district) = sol.districts.get(d_idx) {
            return card.child(render_district_detail(
                d_idx,
                district,
                app.params().balance_alpha,
                cx,
            ));
        }
    }

    if let Some(st_idx) = app.selected_station() {
        if let Some(station) = stations.get(st_idx) {
            return card.child(render_station_detail(station, cx));
        }
    }

    card.child(
        div()
            .text_xs()
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(theme.foreground)
            .child("Inspector"),
    )
    .child(
        div()
            .text_xs()
            .text_color(theme.muted_foreground)
            .child("Click any station on the map or a district row below to inspect hub, balance ratio, and priority tiers."),
    )
}

#[allow(clippy::cast_precision_loss)]
fn render_tier_bars(district: &District, cx: &Context<StudioApp>) -> impl IntoElement {
    let theme = cx.theme();
    let total_members = district.station_count().max(1) as f32;
    let tiers = [
        (
            bss_domain::PriorityTier::Tier1,
            "T1",
            district.priority_distribution[0],
        ),
        (
            bss_domain::PriorityTier::Tier2,
            "T2",
            district.priority_distribution[1],
        ),
        (
            bss_domain::PriorityTier::Tier3,
            "T3",
            district.priority_distribution[2],
        ),
        (
            bss_domain::PriorityTier::Tier4,
            "T4",
            district.priority_distribution[3],
        ),
    ];

    let mut tier_bars = h_flex().gap_1p5().w_full();
    for (tier, label, count) in tiers {
        let pct = (count as f32 / total_members).clamp(0.0, 1.0);
        let tier_col = priority_color(tier);
        tier_bars = tier_bars.child(
            v_flex()
                .flex_1()
                .gap_0p5()
                .child(
                    h_flex()
                        .justify_between()
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child(label),
                        )
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.foreground)
                                .child(format!("{count}")),
                        ),
                )
                .child(
                    div()
                        .h(px(5.0))
                        .w_full()
                        .rounded_full()
                        .bg(theme.border)
                        .child(
                            div()
                                .h_full()
                                .w(gpui_kit::relative(pct))
                                .rounded_full()
                                .bg(tier_col),
                        ),
                ),
        );
    }
    tier_bars
}

fn render_district_detail(
    d_idx: usize,
    district: &District,
    target_alpha: f64,
    cx: &mut Context<StudioApp>,
) -> impl IntoElement {
    let theme = cx.theme();
    let color = district_color(d_idx);
    let ratio = if district.total_flow > 0 {
        f64::from(district.net_flow.0.abs()) / f64::from(district.total_flow)
    } else {
        0.0
    };
    let ratio_ok = ratio <= target_alpha + 1e-6;

    v_flex()
        .gap_2()
        .child(
            h_flex()
                .justify_between()
                .items_center()
                .child(
                    h_flex()
                        .gap_1p5()
                        .items_center()
                        .child(div().size(px(10.0)).rounded_full().bg(color))
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::BOLD)
                                .text_color(theme.foreground)
                                .child(format!(
                                    "District #{} • Hub #{}",
                                    d_idx + 1,
                                    district.hub_id.0
                                )),
                        ),
                )
                .child(
                    div()
                        .id("clear-district-selection")
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _event, _window, cx| {
                            this.select_district(None, cx);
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
                    cx,
                ))
                .child(mini_stat("Net Flow", &format!("{}", district.net_flow), cx))
                .child(mini_stat(
                    "Max Radius",
                    &format!("{} m", district.max_radius.0),
                    cx,
                )),
        )
        .child(
            h_flex()
                .justify_between()
                .items_center()
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child(format!("Total flow: {}", district.total_flow)),
                )
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(if ratio_ok {
                            theme.success
                        } else {
                            theme.danger
                        })
                        .child(format!("Balance {ratio:.3} / α={target_alpha:.2}")),
                ),
        )
        .child(render_tier_bars(district, cx))
}

fn render_station_detail(station: &Station, cx: &Context<StudioApp>) -> impl IntoElement {
    let theme = cx.theme();
    v_flex()
        .gap_1p5()
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::BOLD)
                .text_color(theme.foreground)
                .child(format!(
                    "Station #{} • {:?}",
                    station.id.0, station.priority
                )),
        )
        .child(
            h_flex()
                .justify_between()
                .child(mini_stat("Returns r+", &format!("{}", station.r_plus), cx))
                .child(mini_stat("Pickups r-", &format!("{}", station.r_minus), cx))
                .child(mini_stat(
                    "Net Flow",
                    &format!("{}", station.net_flow()),
                    cx,
                )),
        )
        .child(
            div()
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(format!("Coords: {:.4}, {:.4}", station.lat, station.lon)),
        )
}

fn mini_stat(label: &str, value: &str, cx: &Context<StudioApp>) -> impl IntoElement {
    let theme = cx.theme();
    v_flex()
        .gap_0p5()
        .child(
            div()
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(label.to_string()),
        )
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.foreground)
                .child(value.to_string()),
        )
}

fn render_district_row(
    d_idx: usize,
    district: &District,
    is_selected: bool,
    target_alpha: f64,
    cx: &mut Context<StudioApp>,
) -> impl IntoElement {
    let theme = cx.theme();
    let color = district_color(d_idx);
    let ratio = if district.total_flow > 0 {
        f64::from(district.net_flow.0.abs()) / f64::from(district.total_flow)
    } else {
        0.0
    };

    let row_bg = if is_selected {
        theme.primary.alpha(0.16)
    } else {
        theme.background.alpha(0.45)
    };
    let row_border = if is_selected {
        theme.primary
    } else {
        theme.border.alpha(0.55)
    };
    let ratio_color = if ratio <= target_alpha + 1e-6 {
        theme.muted_foreground
    } else {
        theme.danger
    };

    div()
        .id(("district-row", d_idx))
        .px_2()
        .py_1p5()
        .rounded_sm()
        .border_1()
        .border_color(row_border)
        .bg(row_bg)
        .cursor_pointer()
        .on_click(cx.listener(move |this, _event, _window, cx| {
            let next = if this.selected_district() == Some(d_idx) {
                None
            } else {
                Some(d_idx)
            };
            this.select_district(next, cx);
        }))
        .child(
            h_flex()
                .justify_between()
                .items_center()
                .child(
                    h_flex()
                        .gap_1p5()
                        .items_center()
                        .child(div().size(px(8.0)).rounded_full().bg(color))
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.foreground)
                                .child(format!("D{} • Hub #{}", d_idx + 1, district.hub_id.0)),
                        ),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child(format!("{} st", district.station_count())),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(ratio_color)
                                .child(format!("α={ratio:.2}")),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child(format!("{}m", district.max_radius.0)),
                        ),
                ),
        )
}

fn render_districts_list(
    app: &StudioApp,
    snapshot: Option<&LiveRunSnapshot>,
    cx: &mut Context<StudioApp>,
) -> impl IntoElement {
    let muted_fg = cx.theme().muted_foreground;
    let primary = cx.theme().primary;
    let selected = app.selected_district();
    let target_alpha = app.params().balance_alpha;

    let mut body = v_flex().gap_1();
    if let Some(sol) = snapshot.map(|s| &s.solution) {
        for (d_idx, district) in sol.districts.iter().enumerate() {
            body = body.child(render_district_row(
                d_idx,
                district,
                selected == Some(d_idx),
                target_alpha,
                cx,
            ));
        }
    } else {
        body = body.child(
            div()
                .p_2()
                .text_xs()
                .text_color(muted_fg)
                .child("District breakdown appears once a solution is computed."),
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
                        .text_color(muted_fg)
                        .child(format!("DISTRICTS ({count_label})")),
                )
                .children(selected.map(|_| {
                    div()
                        .id("show-all-districts")
                        .text_xs()
                        .text_color(primary)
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

fn truncate_label(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    let prefix: String = text.chars().take(max_chars.saturating_sub(3)).collect();
    format!("{prefix}...")
}
