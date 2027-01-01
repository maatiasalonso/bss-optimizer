use std::sync::{Arc, OnceLock};

use bss_engine::infrastructure::export::original_baseline::BaselineComparisonRow;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{h_flex, v_flex, ActiveTheme as _};
use gpui_kit::{
    canvas, div, point, px, quad, App, BorderStyle, Bounds, Context, Corners, Font, FontFeatures,
    FontWeight, Hsla, InteractiveElement as _, IntoElement, ParentElement as _, PathBuilder,
    Pixels, SharedString, StatefulInteractiveElement as _, Styled as _, TextAlign, TextRun, Window,
};

use crate::app::{BenchmarkInstanceFilter, BenchmarkMetric, StudioApp};
use crate::panels::metrics::format_thousands;
use crate::state::{BenchmarkExplorerData, METHODOLOGY_NOTE};
use crate::theme::StudioSurface;

const SERIES_LABEL_ORIGINAL: &str = "Original 2020 (Julia / Gurobi, 8 threads)";
const SERIES_LABEL_NEIGHBOUR: &str = "Neighbour Cells (Rust / HiGHS)";
const SERIES_LABEL_FREE: &str = "Free (Rust / HiGHS)";
const TAB_TITLE: &str = "Benchmark Explorer";
const DISCLAIMER_TITLE: &str = "Comparison Methodology";

fn tabular_font_features() -> FontFeatures {
    static TABULAR: OnceLock<FontFeatures> = OnceLock::new();
    TABULAR
        .get_or_init(|| FontFeatures(Arc::new(vec![("tnum".to_string(), 1)])))
        .clone()
}

/// Renders Tab 2: Benchmark Explorer comparing `paper-grid.json` against
/// `original-2020-baseline.json` side by side without derived ratios.
pub fn render_benchmark_explorer(
    app: &StudioApp,
    _window: &mut Window,
    cx: &mut Context<StudioApp>,
) -> impl IntoElement {
    let surface = StudioSurface::for_dark(cx.theme().is_dark());

    let data = match app.benchmark_data() {
        Ok(data) => data,
        Err(err) => {
            return v_flex()
                .size_full()
                .bg(surface.canvas_bg)
                .pt(px(72.0))
                .px_8()
                .pb_8()
                .items_center()
                .justify_center()
                .child(
                    v_flex()
                        .max_w(px(560.0))
                        .p_5()
                        .rounded_xl()
                        .bg(surface.panel_bg)
                        .border_1()
                        .border_color(surface.danger.alpha(0.45))
                        .shadow_md()
                        .gap_2()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::BOLD)
                                .text_color(surface.danger)
                                .child("Benchmark Artifacts Unavailable"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(surface.text_secondary)
                                .child(err.clone()),
                        ),
                )
                .into_any_element();
        }
    };

    let filter = app.benchmark_instance_filter();
    let metric = app.benchmark_metric();
    let filtered_rows = filter_rows(&data.rows, filter);

    v_flex()
        .id("benchmark-explorer-scroll")
        .size_full()
        .overflow_y_scrollbar()
        .bg(surface.canvas_bg)
        .pt(px(72.0))
        .px_8()
        .pb_8()
        .child(
            v_flex()
                .max_w(px(1240.0))
                .w_full()
                .mx_auto()
                .gap_5()
                .child(render_metadata_header(data, &surface))
                .child(render_methodology_disclaimer(&surface))
                .child(render_filter_bar(
                    filter,
                    metric,
                    filtered_rows.len(),
                    &surface,
                    cx,
                ))
                .child(render_grouped_bar_chart_card(
                    &filtered_rows,
                    metric,
                    &surface,
                ))
                .child(render_comparison_table(&filtered_rows, &surface)),
        )
        .into_any_element()
}

fn filter_rows(
    rows: &[BaselineComparisonRow],
    filter: BenchmarkInstanceFilter,
) -> Vec<BaselineComparisonRow> {
    rows.iter()
        .filter(|row| match filter {
            BenchmarkInstanceFilter::All => true,
            BenchmarkInstanceFilter::Ecobici452 => row.instance_file.contains("Ins_PT_452_15"),
            BenchmarkInstanceFilter::PtV1 => row.instance_file.contains("PT_V1"),
            BenchmarkInstanceFilter::PtV2 => row.instance_file.contains("PT_V2"),
        })
        .cloned()
        .collect()
}

fn short_instance_name(instance_file: &str) -> &str {
    instance_file
        .strip_prefix("data/")
        .unwrap_or(instance_file)
        .strip_suffix(".dat")
        .unwrap_or(instance_file)
}

fn render_metadata_header(
    data: &BenchmarkExplorerData,
    surface: &StudioSurface,
) -> impl IntoElement {
    let cpu_label = data
        .report
        .machine
        .cpu_model
        .as_deref()
        .unwrap_or(&data.report.machine.cpu_architecture);

    h_flex()
        .w_full()
        .justify_between()
        .items_end()
        .flex_wrap()
        .gap_4()
        .child(
            v_flex()
                .gap_1()
                .child(
                    div()
                        .text_xl()
                        .font_weight(FontWeight::BOLD)
                        .text_color(surface.text_primary)
                        .child(TAB_TITLE),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(surface.text_secondary)
                        .child(format!(
                            "Paper Grid ({} cells) vs Original 2020 Baseline ({} matched settings)",
                            data.report.rows.len(),
                            data.rows.len()
                        )),
                ),
        )
        .child(
            h_flex()
                .gap_2()
                .flex_wrap()
                .child(meta_pill("Solver", &data.report.solver, surface))
                .child(meta_pill("Recorded", &data.report.recorded_on, surface))
                .child(meta_pill(
                    "Machine",
                    &format!("{cpu_label} ({} cores)", data.report.machine.core_count),
                    surface,
                )),
        )
}

fn meta_pill(label: &str, value: &str, surface: &StudioSurface) -> impl IntoElement {
    h_flex()
        .px_3()
        .py_1p5()
        .rounded_lg()
        .bg(surface.panel_bg)
        .border_1()
        .border_color(surface.panel_border)
        .shadow_sm()
        .gap_1p5()
        .child(
            div()
                .text_xs()
                .text_color(surface.text_muted)
                .child(format!("{label}:")),
        )
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(surface.text_primary)
                .child(value.to_string()),
        )
}

fn render_methodology_disclaimer(surface: &StudioSurface) -> impl IntoElement {
    v_flex()
        .w_full()
        .px_4()
        .py_3()
        .rounded_lg()
        .bg(surface.panel_subtle)
        .border_l_2()
        .border_color(surface.accent_border)
        .gap_1()
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(surface.text_primary)
                .child(DISCLAIMER_TITLE),
        )
        .child(
            div()
                .text_xs()
                .text_color(surface.text_secondary)
                .child(METHODOLOGY_NOTE),
        )
}

fn render_filter_bar(
    filter: BenchmarkInstanceFilter,
    metric: BenchmarkMetric,
    row_count: usize,
    surface: &StudioSurface,
    cx: &mut Context<StudioApp>,
) -> impl IntoElement {
    let filters = [
        (BenchmarkInstanceFilter::All, "All Instances"),
        (BenchmarkInstanceFilter::Ecobici452, "Ins_PT_452_15"),
        (BenchmarkInstanceFilter::PtV1, "PT_V1"),
        (BenchmarkInstanceFilter::PtV2, "PT_V2"),
    ];

    let mut filter_group = h_flex().gap_2().items_center().flex_wrap();
    for (idx, (item, label)) in filters.into_iter().enumerate() {
        let is_active = filter == item;
        filter_group = filter_group.child(
            glass_pill(("bench-filter", idx), label, is_active, surface).on_click(cx.listener(
                move |this, _event, _window, cx| {
                    this.set_benchmark_instance_filter(item, cx);
                },
            )),
        );
    }

    let metrics = [
        (BenchmarkMetric::ObjectiveDistance, "Objective Distance (m)"),
        (BenchmarkMetric::RuntimeSeconds, "Runtime (s)"),
    ];

    let mut metric_group = h_flex().gap_2().items_center().flex_wrap();
    for (idx, (item, label)) in metrics.into_iter().enumerate() {
        let is_active = metric == item;
        metric_group = metric_group.child(
            glass_pill(("bench-metric", idx), label, is_active, surface).on_click(cx.listener(
                move |this, _event, _window, cx| {
                    this.set_benchmark_metric(item, cx);
                },
            )),
        );
    }

    h_flex()
        .w_full()
        .justify_between()
        .items_center()
        .flex_wrap()
        .gap_3()
        .child(
            h_flex()
                .gap_3()
                .items_center()
                .flex_wrap()
                .child(filter_group)
                .child(
                    div()
                        .text_xs()
                        .text_color(surface.text_muted)
                        .child(format!("{row_count} settings")),
                ),
        )
        .child(metric_group)
}

fn glass_pill(
    id: (&'static str, usize),
    label: &'static str,
    is_active: bool,
    surface: &StudioSurface,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let pill = div()
        .id(id)
        .px_3()
        .py_1p5()
        .rounded_full()
        .border_1()
        .text_xs()
        .cursor_pointer()
        .child(label);

    if is_active {
        pill.bg(surface.accent_soft)
            .border_color(surface.accent_border)
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(surface.accent)
    } else {
        let hover_background = surface.panel_hover;
        let hover_text = surface.text_primary;
        pill.bg(surface.panel_subtle)
            .border_color(surface.panel_border)
            .font_weight(FontWeight::MEDIUM)
            .text_color(surface.text_secondary)
            .hover(move |style| style.bg(hover_background).text_color(hover_text))
    }
}

fn render_grouped_bar_chart_card(
    rows: &[BaselineComparisonRow],
    metric: BenchmarkMetric,
    surface: &StudioSurface,
) -> impl IntoElement {
    let chart_rows = rows.to_vec();
    let chart_surface = *surface;

    let metric_title = match metric {
        BenchmarkMetric::ObjectiveDistance => "Best Objective Distance (meters, lower is shorter)",
        BenchmarkMetric::RuntimeSeconds => "Wall-Clock Runtime (seconds)",
    };

    v_flex()
        .w_full()
        .p_5()
        .rounded_xl()
        .bg(surface.panel_bg)
        .border_1()
        .border_color(surface.panel_border)
        .shadow_md()
        .gap_4()
        .child(
            h_flex()
                .justify_between()
                .items_center()
                .flex_wrap()
                .gap_3()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(surface.text_primary)
                        .child(metric_title),
                )
                .child(
                    h_flex()
                        .gap_4()
                        .flex_wrap()
                        .child(legend_item(
                            surface.chart_original,
                            SERIES_LABEL_ORIGINAL,
                            surface,
                        ))
                        .child(legend_item(
                            surface.chart_cells,
                            SERIES_LABEL_NEIGHBOUR,
                            surface,
                        ))
                        .child(legend_item(surface.chart_free, SERIES_LABEL_FREE, surface)),
                ),
        )
        .child(
            div()
                .h(px(252.0))
                .w_full()
                .rounded_lg()
                .bg(surface.canvas_bg.alpha(0.55))
                .border_1()
                .border_color(surface.divider)
                .child(
                    canvas(
                        move |_bounds, _window, _cx| (),
                        move |bounds, (), window, cx| {
                            paint_grouped_bars(
                                bounds,
                                &chart_rows,
                                metric,
                                &chart_surface,
                                window,
                                cx,
                            );
                        },
                    )
                    .size_full(),
                ),
        )
}

fn legend_item(color: Hsla, label: &str, surface: &StudioSurface) -> impl IntoElement {
    h_flex()
        .gap_1p5()
        .items_center()
        .child(div().size(px(10.0)).rounded_xs().bg(color))
        .child(
            div()
                .text_xs()
                .text_color(surface.text_secondary)
                .child(label.to_string()),
        )
}

#[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
fn paint_grouped_bars(
    bounds: Bounds<Pixels>,
    rows: &[BaselineComparisonRow],
    metric: BenchmarkMetric,
    surface: &StudioSurface,
    window: &mut Window,
    cx: &mut App,
) {
    let origin_x = f32::from(bounds.origin.x);
    let origin_y = f32::from(bounds.origin.y);
    let width = f32::from(bounds.size.width);
    let height = f32::from(bounds.size.height);
    if width < 80.0 || height < 80.0 || rows.is_empty() {
        return;
    }

    let pad_l = 68.0;
    let pad_r = 20.0;
    let pad_t = 20.0;
    let pad_b = 44.0;
    let plot_w = (width - pad_l - pad_r).max(1.0);
    let plot_h = (height - pad_t - pad_b).max(1.0);

    let max_val = rows
        .iter()
        .flat_map(|row| extract_bar_values(row, metric))
        .flatten()
        .fold(1.0_f64, f64::max);

    paint_bar_chart_grid(
        origin_x,
        origin_y,
        width,
        pad_l,
        pad_r,
        pad_t,
        plot_h,
        max_val,
        metric,
        surface.text_muted,
        surface.divider,
        window,
        cx,
    );

    let group_w = plot_w / rows.len() as f32;
    let inner_w = (group_w * 0.72).max(9.0);
    let bar_gap = 3.0;
    let bar_w = ((inner_w - bar_gap * 2.0) / 3.0).clamp(4.0, 26.0);

    for (idx, row) in rows.iter().enumerate() {
        let group_center = origin_x + pad_l + group_w * (idx as f32 + 0.5);
        paint_bar_group(
            row,
            metric,
            max_val,
            group_center,
            group_w,
            bar_w,
            bar_gap,
            origin_y + pad_t,
            plot_h,
            surface,
            window,
            cx,
        );
    }
}

#[allow(clippy::cast_precision_loss)]
fn extract_bar_values(row: &BaselineComparisonRow, metric: BenchmarkMetric) -> [Option<f64>; 3] {
    match metric {
        BenchmarkMetric::ObjectiveDistance => [
            row.original_best_m.map(f64::from),
            row.neighbour_cells_best_m.map(f64::from),
            row.free_best_m.map(f64::from),
        ],
        BenchmarkMetric::RuntimeSeconds => [
            row.original_runtime_s,
            row.neighbour_cells_runtime_ms.map(|ms| ms as f64 / 1000.0),
            row.free_runtime_ms.map(|ms| ms as f64 / 1000.0),
        ],
    }
}

#[allow(
    clippy::too_many_arguments,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]
fn paint_bar_chart_grid(
    origin_x: f32,
    origin_y: f32,
    width: f32,
    pad_l: f32,
    pad_r: f32,
    pad_t: f32,
    plot_h: f32,
    max_val: f64,
    metric: BenchmarkMetric,
    muted_fg: Hsla,
    grid_color: Hsla,
    window: &mut Window,
    cx: &mut App,
) {
    for step in 0..=4 {
        let frac = step as f32 / 4.0;
        let y = origin_y + pad_t + plot_h * (1.0 - frac);
        let mut grid = PathBuilder::stroke(px(1.0));
        grid.move_to(point(px(origin_x + pad_l), px(y)));
        grid.line_to(point(px(origin_x + width - pad_r), px(y)));
        if let Ok(path) = grid.build() {
            window.paint_path(path, grid_color);
        }

        let tick_val = (max_val * f64::from(frac)).max(0.0);
        let tick_text = match metric {
            BenchmarkMetric::ObjectiveDistance => format_thousands(tick_val.round() as u32),
            BenchmarkMetric::RuntimeSeconds => format!("{tick_val:.0}s"),
        };
        paint_label(
            &tick_text,
            origin_x + 4.0,
            y - 6.0,
            pad_l - 12.0,
            TextAlign::Right,
            muted_fg,
            window,
            cx,
        );
    }
}

#[allow(
    clippy::too_many_arguments,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation
)]
fn paint_bar_group(
    row: &BaselineComparisonRow,
    metric: BenchmarkMetric,
    max_val: f64,
    group_center: f32,
    group_w: f32,
    bar_w: f32,
    bar_gap: f32,
    plot_top: f32,
    plot_h: f32,
    surface: &StudioSurface,
    window: &mut Window,
    cx: &mut App,
) {
    let used_group_w = bar_w * 3.0 + bar_gap * 2.0;
    let group_left = group_center - used_group_w * 0.5;
    let series_colors = [
        surface.chart_original,
        surface.chart_cells,
        surface.chart_free,
    ];

    for (s_idx, maybe_val) in extract_bar_values(row, metric).into_iter().enumerate() {
        let bx = group_left + s_idx as f32 * (bar_w + bar_gap);
        if let Some(val) = maybe_val {
            let h_frac = (val / max_val).clamp(0.0, 1.0) as f32;
            let bh = (h_frac * plot_h).max(2.0);
            let top = plot_top + plot_h - bh;
            let rect = Bounds::from_corners(
                point(px(bx), px(top)),
                point(px(bx + bar_w), px(plot_top + plot_h)),
            );
            let cap_radius = px(3.0_f32.min(bh * 0.5).min(bar_w * 0.5));
            let bar_corners = Corners {
                top_left: cap_radius,
                top_right: cap_radius,
                bottom_right: px(0.0),
                bottom_left: px(0.0),
            };
            window.paint_quad(quad(
                rect,
                bar_corners,
                series_colors[s_idx],
                px(0.0),
                Hsla::transparent_black(),
                BorderStyle::Solid,
            ));
        } else {
            paint_label(
                "-",
                bx,
                plot_top + plot_h - 12.0,
                bar_w,
                TextAlign::Center,
                surface.text_muted,
                window,
                cx,
            );
        }
    }

    let short = short_instance_name(&row.instance_file);
    let compact_inst = match short {
        "Ins_PT_452_15" => "452",
        other => other,
    };
    let label_top = plot_top + plot_h + 6.0;
    paint_label(
        compact_inst,
        group_center - group_w * 0.5,
        label_top,
        group_w,
        TextAlign::Center,
        surface.text_primary,
        window,
        cx,
    );
    paint_label(
        &format!("α{:.1} β{}", row.balance_alpha, row.priority_beta),
        group_center - group_w * 0.5,
        label_top + 13.0,
        group_w,
        TextAlign::Center,
        surface.text_muted,
        window,
        cx,
    );
}

#[allow(clippy::too_many_arguments)]
fn paint_label(
    text: &str,
    x: f32,
    y: f32,
    align_w: f32,
    align: TextAlign,
    color: Hsla,
    window: &mut Window,
    cx: &mut App,
) {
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
        align,
        Some(px(align_w.max(8.0))),
        window,
        cx,
    );
}

fn render_comparison_table(
    rows: &[BaselineComparisonRow],
    surface: &StudioSurface,
) -> impl IntoElement {
    let mut table = v_flex()
        .w_full()
        .rounded_xl()
        .bg(surface.panel_bg)
        .border_1()
        .border_color(surface.panel_border)
        .shadow_md()
        .overflow_hidden()
        .child(render_table_header(surface));

    let total = rows.len();
    for (idx, row) in rows.iter().enumerate() {
        let is_last = idx + 1 == total;
        table = table.child(render_table_row(row, idx, is_last, surface));
    }

    table
}

fn render_table_header(surface: &StudioSurface) -> impl IntoElement {
    h_flex()
        .w_full()
        .px_5()
        .py_3()
        .bg(surface.panel_subtle)
        .border_b_1()
        .border_color(surface.panel_border)
        .items_center()
        .gap_2()
        .child(
            div()
                .flex_1()
                .min_w(px(120.0))
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(surface.text_muted)
                .child("Instance"),
        )
        .child(table_head_cell("N", 46.0, true, surface))
        .child(table_head_cell("α", 44.0, true, surface))
        .child(table_head_cell("β", 38.0, true, surface))
        .child(table_head_cell("Orig Best (m)", 96.0, true, surface))
        .child(table_head_cell("Orig Time", 76.0, true, surface))
        .child(table_head_cell("Cells Best (m)", 100.0, true, surface))
        .child(table_head_cell("Cells Time", 78.0, true, surface))
        .child(table_head_cell("Cells Feas", 80.0, false, surface))
        .child(table_head_cell("Free Best (m)", 100.0, true, surface))
        .child(table_head_cell("Free Time", 76.0, true, surface))
        .child(table_head_cell("Free Feas", 80.0, false, surface))
}

fn table_head_cell(
    label: &str,
    width: f32,
    align_right: bool,
    surface: &StudioSurface,
) -> impl IntoElement {
    let mut cell = div()
        .w(px(width))
        .flex_shrink_0()
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(surface.text_muted);
    if align_right {
        cell = cell.text_right();
    }
    cell.child(label.to_string())
}

#[allow(clippy::cast_precision_loss)]
fn render_table_row(
    row: &BaselineComparisonRow,
    row_idx: usize,
    is_last: bool,
    surface: &StudioSurface,
) -> impl IntoElement {
    let orig_best = row
        .original_best_m
        .map_or_else(|| "-".to_string(), format_thousands);
    let orig_time = row
        .original_runtime_s
        .map_or_else(|| "-".to_string(), |s| format!("{s:.0}s"));
    let cell_best = row
        .neighbour_cells_best_m
        .map_or_else(|| "-".to_string(), format_thousands);
    let cell_time = row.neighbour_cells_runtime_ms.map_or_else(
        || "-".to_string(),
        |ms| format!("{:.0}s", ms as f64 / 1000.0),
    );
    let free_best = row
        .free_best_m
        .map_or_else(|| "-".to_string(), format_thousands);
    let free_time = row.free_runtime_ms.map_or_else(
        || "-".to_string(),
        |ms| format!("{:.0}s", ms as f64 / 1000.0),
    );

    let mut row_el = h_flex()
        .w_full()
        .px_5()
        .py_2p5()
        .items_center()
        .gap_2()
        .child(
            div()
                .flex_1()
                .min_w(px(120.0))
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(surface.text_primary)
                .child(short_instance_name(&row.instance_file).to_string()),
        )
        .child(table_val_cell(
            &format!("{}", row.stations),
            46.0,
            true,
            surface.text_secondary,
        ))
        .child(table_val_cell(
            &format!("{:.1}", row.balance_alpha),
            44.0,
            true,
            surface.text_secondary,
        ))
        .child(table_val_cell(
            &format!("{}", row.priority_beta),
            38.0,
            true,
            surface.text_secondary,
        ))
        .child(table_val_cell(&orig_best, 96.0, true, surface.text_primary))
        .child(table_val_cell(
            &orig_time,
            76.0,
            true,
            surface.text_secondary,
        ))
        .child(table_val_cell(
            &cell_best,
            100.0,
            true,
            surface.text_primary,
        ))
        .child(table_val_cell(
            &cell_time,
            78.0,
            true,
            surface.text_secondary,
        ))
        .child(feasibility_pill(row.neighbour_cells_feasible, surface))
        .child(table_val_cell(
            &free_best,
            100.0,
            true,
            surface.text_primary,
        ))
        .child(table_val_cell(
            &free_time,
            76.0,
            true,
            surface.text_secondary,
        ))
        .child(feasibility_pill(row.free_feasible, surface));

    if row_idx % 2 == 1 {
        row_el = row_el.bg(surface.panel_subtle.alpha(0.28));
    }
    if !is_last {
        row_el = row_el.border_b_1().border_color(surface.divider);
    }

    row_el
}

fn table_val_cell(text: &str, width: f32, align_right: bool, color: Hsla) -> impl IntoElement {
    let mut cell = div()
        .w(px(width))
        .flex_shrink_0()
        .text_xs()
        .text_color(color);
    if align_right {
        cell = cell.text_right().font_features(tabular_font_features());
    }
    cell.child(text.to_string())
}

fn feasibility_pill(feasible: Option<bool>, surface: &StudioSurface) -> impl IntoElement {
    let (label, bg, fg, border) = match feasible {
        Some(true) => (
            "Feasible",
            surface.accent_soft,
            surface.accent,
            surface.accent_border,
        ),
        Some(false) => (
            "Violated",
            surface.danger_soft,
            surface.danger,
            surface.danger.alpha(0.35),
        ),
        None => (
            "No Sol",
            surface.panel_subtle,
            surface.text_muted,
            surface.divider,
        ),
    };

    h_flex().w(px(80.0)).flex_shrink_0().child(
        div()
            .px_2()
            .py_0p5()
            .rounded_full()
            .bg(bg)
            .border_1()
            .border_color(border)
            .text_xs()
            .font_weight(FontWeight::MEDIUM)
            .text_color(fg)
            .child(label),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::STUDIO_PRESETS;

    const BANNED_MARKETING_TERMS: [&str; 9] = [
        "sota",
        "subsecond",
        "state of the art",
        "production grade",
        "< 1 second",
        "faster",
        "speedup",
        "quicker",
        "120 fps",
    ];

    fn assert_no_banned_terms(text: &str, label: &str) {
        let lower = text.to_lowercase();
        for banned in BANNED_MARKETING_TERMS {
            assert!(
                !lower.contains(banned),
                "{label} contains banned term '{banned}': {text}"
            );
        }
    }

    #[test]
    fn studio_copy_complies_with_gate_4_vocabulary_rules() {
        assert_no_banned_terms(METHODOLOGY_NOTE, "METHODOLOGY_NOTE");
        assert_no_banned_terms(TAB_TITLE, "TAB_TITLE");
        assert_no_banned_terms(DISCLAIMER_TITLE, "DISCLAIMER_TITLE");
        assert_no_banned_terms(SERIES_LABEL_ORIGINAL, "SERIES_LABEL_ORIGINAL");
        assert_no_banned_terms(SERIES_LABEL_NEIGHBOUR, "SERIES_LABEL_NEIGHBOUR");
        assert_no_banned_terms(SERIES_LABEL_FREE, "SERIES_LABEL_FREE");

        for preset in &STUDIO_PRESETS {
            assert_no_banned_terms(preset.name, "preset.name");
            assert_no_banned_terms(preset.subtitle, "preset.subtitle");
        }
    }
}
