use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::slider::Slider;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{h_flex, v_flex, Disableable as _, Sizable as _};
use gpui_kit::StatefulInteractiveElement as _;
use gpui_kit::{
    div, px, Context, FontWeight, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement as _, Styled as _, Window,
};

use crate::app::StudioApp;
use crate::state::{ClusterMethod, InstanceChoice, RunParams, SolverStatus, STUDIO_PRESETS};
use crate::theme::StudioSurface;

const PRESET_DISPLAY: [(&str, &str); 4] = [
    ("CDMX 452 Showcase", "452 · K=15"),
    ("Paper Neighbour-Cells", "452 · Grid"),
    ("Strict Balance", "452 · α=0.2"),
    ("Compact V1", "224 · K=7"),
];

/// Renders the floating left Launch & Controls card (or its collapsed `Controls ›` pill).
pub fn render_floating_controls(
    app: &StudioApp,
    _window: &mut Window,
    cx: &mut Context<StudioApp>,
) -> impl IntoElement {
    let surface = StudioSurface::for_dark(app.is_dark());
    let panel_hover = surface.panel_hover;

    if app.controls_collapsed() {
        return div()
            .id("floating-controls-collapsed")
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .absolute()
            .top(px(68.0))
            .left(px(16.0))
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
                this.toggle_controls_collapsed(cx);
            }))
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(surface.text_primary)
                    .child("Controls ›"),
            )
            .into_any_element();
    }

    let is_running = matches!(app.solver_status(), SolverStatus::Running { .. });
    let has_solution = app.latest_snapshot().is_some();
    let has_instance = app.loaded_instance().is_some();
    let show_advanced = app.show_advanced();

    let mut card = v_flex()
        .id("floating-controls-card")
        .occlude()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .absolute()
        .top(px(68.0))
        .left(px(16.0))
        .w(px(276.0))
        .p_3p5()
        .gap_3()
        .rounded_xl()
        .bg(surface.panel_bg)
        .border_1()
        .border_color(surface.panel_border)
        .shadow_lg();

    if show_advanced {
        card = card.max_h(px(760.0));
    }

    card.child(render_card_header(&surface, cx))
        .child(render_presets_list(app, &surface, cx))
        .child(hairline_divider(&surface))
        .child(render_core_sliders(app, &surface, is_running, cx))
        .child(hairline_divider(&surface))
        .child(render_advanced_disclosure(
            app,
            &surface,
            show_advanced,
            is_running,
            cx,
        ))
        .child(render_primary_cta(
            app.solver_status(),
            has_solution,
            has_instance,
            &surface,
            cx,
        ))
        .into_any_element()
}

fn hairline_divider(surface: &StudioSurface) -> impl IntoElement {
    div().h(px(1.0)).w_full().bg(surface.divider)
}

fn render_card_header(surface: &StudioSurface, cx: &mut Context<StudioApp>) -> impl IntoElement {
    let panel_hover = surface.panel_hover;
    let text_primary = surface.text_primary;

    h_flex()
        .justify_between()
        .items_center()
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(surface.text_muted)
                .child("SCENARIO"),
        )
        .child(
            div()
                .id("collapse-controls-btn")
                .px_1p5()
                .py_0p5()
                .rounded_md()
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(surface.text_muted)
                .cursor_pointer()
                .hover(move |s| s.bg(panel_hover).text_color(text_primary))
                .on_click(cx.listener(|this, _event, _window, cx| {
                    this.toggle_controls_collapsed(cx);
                }))
                .child("‹"),
        )
}

fn render_presets_list(
    app: &StudioApp,
    surface: &StudioSurface,
    cx: &mut Context<StudioApp>,
) -> impl IntoElement {
    let active_idx = app.active_preset_idx();
    let panel_hover = surface.panel_hover;
    let mut list = v_flex().gap_1();

    for (idx, preset) in STUDIO_PRESETS.iter().enumerate() {
        let is_selected = active_idx == Some(idx);
        let (title, tag) = PRESET_DISPLAY
            .get(idx)
            .copied()
            .unwrap_or((preset.name, preset.subtitle));

        let mut row = h_flex()
            .id(("preset-row", idx))
            .px_2()
            .py_1p5()
            .rounded_lg()
            .justify_between()
            .items_center()
            .gap_2()
            .cursor_pointer()
            .on_click(cx.listener(move |this, _event, window, cx| {
                this.apply_preset(idx, window, cx);
            }));

        if is_selected {
            row = row.bg(surface.accent_soft);
        } else {
            row = row.hover(move |s| s.bg(panel_hover));
        }

        let left_cluster = h_flex()
            .gap_2()
            .items_center()
            .min_w_0()
            .child(
                div()
                    .w(px(2.0))
                    .h(px(14.0))
                    .rounded_full()
                    .bg(if is_selected {
                        surface.accent
                    } else {
                        gpui_kit::Hsla::transparent_black()
                    }),
            )
            .child(
                div()
                    .text_xs()
                    .font_weight(if is_selected {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::MEDIUM
                    })
                    .text_color(if is_selected {
                        surface.text_primary
                    } else {
                        surface.text_secondary
                    })
                    .truncate()
                    .child(title),
            );

        let right_tag = div()
            .text_xs()
            .flex_shrink_0()
            .text_color(surface.text_muted)
            .child(tag);

        list = list.child(row.child(left_cluster).child(right_tag));
    }

    list
}

fn render_core_sliders(
    app: &StudioApp,
    surface: &StudioSurface,
    is_running: bool,
    cx: &mut Context<StudioApp>,
) -> impl IntoElement {
    let params = app.params();
    let max_k = app
        .loaded_instance()
        .map_or(40, |inst| inst.stations.len().min(60));

    v_flex()
        .gap_3()
        .child(render_k_control(
            app,
            params.num_clusters,
            max_k,
            is_running,
            surface,
            cx,
        ))
        .child(render_alpha_control(
            app,
            params.balance_alpha,
            is_running,
            surface,
        ))
}

fn render_k_control(
    app: &StudioApp,
    num_clusters: usize,
    max_k: usize,
    is_running: bool,
    surface: &StudioSurface,
    cx: &mut Context<StudioApp>,
) -> impl IntoElement {
    v_flex()
        .gap_1p5()
        .child(
            h_flex()
                .justify_between()
                .items_center()
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(surface.text_primary)
                        .child("Districts (K)"),
                )
                .child(
                    h_flex()
                        .gap_1()
                        .items_center()
                        .child(ghost_stepper_btn(
                            "k-minus",
                            "−",
                            is_running || num_clusters <= 2,
                            surface,
                            cx.listener(|this, _event, window, cx| {
                                this.step_num_clusters(-1, window, cx);
                            }),
                        ))
                        .child(
                            div()
                                .min_w(px(24.0))
                                .text_center()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(surface.text_primary)
                                .child(format!("{num_clusters}")),
                        )
                        .child(ghost_stepper_btn(
                            "k-plus",
                            "+",
                            is_running || num_clusters >= max_k,
                            surface,
                            cx.listener(|this, _event, window, cx| {
                                this.step_num_clusters(1, window, cx);
                            }),
                        )),
                ),
        )
        .child(Slider::new(app.slider_k()).disabled(is_running))
}

fn render_alpha_control(
    app: &StudioApp,
    alpha: f64,
    is_running: bool,
    surface: &StudioSurface,
) -> impl IntoElement {
    v_flex()
        .gap_1p5()
        .child(
            h_flex()
                .justify_between()
                .items_center()
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(surface.text_primary)
                        .child("Flow Balance (α)"),
                )
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(surface.text_primary)
                        .child(format!("{alpha:.2}")),
                ),
        )
        .child(Slider::new(app.slider_alpha()).disabled(is_running))
}

fn ghost_stepper_btn(
    id: &'static str,
    label: &'static str,
    disabled: bool,
    surface: &StudioSurface,
    on_click: impl Fn(&gpui_kit::ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
) -> impl IntoElement {
    let panel_hover = surface.panel_hover;
    let mut btn = div()
        .id(id)
        .w(px(20.0))
        .h(px(20.0))
        .rounded_md()
        .flex()
        .items_center()
        .justify_center()
        .bg(surface.panel_subtle)
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(if disabled {
            surface.text_muted
        } else {
            surface.text_primary
        });

    if !disabled {
        btn = btn
            .cursor_pointer()
            .hover(move |s| s.bg(panel_hover))
            .on_click(on_click);
    }

    btn.child(label)
}

fn render_advanced_disclosure(
    app: &StudioApp,
    surface: &StudioSurface,
    show_advanced: bool,
    is_running: bool,
    cx: &mut Context<StudioApp>,
) -> impl IntoElement {
    let params = app.params();
    let chevron = if show_advanced { "▾" } else { "▸" };
    let hint = format!(
        "β={} · {} · {} iters",
        params.priority_beta,
        params.method.label(),
        params.max_iterations
    );
    let panel_hover = surface.panel_hover;

    let header = h_flex()
        .id("toggle-advanced-btn")
        .px_1()
        .py_1()
        .rounded_lg()
        .justify_between()
        .items_center()
        .gap_2()
        .cursor_pointer()
        .hover(move |s| s.bg(panel_hover))
        .on_click(cx.listener(|this, _event, _window, cx| {
            this.toggle_show_advanced(cx);
        }))
        .child(
            h_flex()
                .gap_1p5()
                .items_center()
                .child(
                    div()
                        .text_xs()
                        .text_color(surface.text_muted)
                        .child(chevron),
                )
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(surface.text_secondary)
                        .child("Solver & Constraints"),
                ),
        )
        .children((!show_advanced).then(|| {
            div()
                .text_xs()
                .text_color(surface.text_muted)
                .truncate()
                .child(hint)
        }));

    let mut container = v_flex().gap_2().child(header);
    if show_advanced {
        container = container.child(render_advanced_body(app, params, surface, is_running, cx));
    }
    container
}

fn render_advanced_body(
    app: &StudioApp,
    params: &RunParams,
    surface: &StudioSurface,
    is_running: bool,
    cx: &mut Context<StudioApp>,
) -> impl IntoElement {
    v_flex()
        .id("controls-advanced-scroll")
        .max_h(px(280.0))
        .overflow_y_scrollbar()
        .gap_2p5()
        .pt_1()
        .child(render_dataset_pills(
            params.instance,
            is_running,
            surface,
            cx,
        ))
        .child(render_beta_control(
            app,
            params.priority_beta,
            is_running,
            surface,
            cx,
        ))
        .child(render_iterations_control(
            app,
            params.max_iterations,
            is_running,
            surface,
        ))
        .child(render_clustering_pills(
            params.method,
            is_running,
            surface,
            cx,
        ))
        .child(render_rule_switches(params, is_running, surface, cx))
}

fn render_dataset_pills(
    current: InstanceChoice,
    is_running: bool,
    surface: &StudioSurface,
    cx: &mut Context<StudioApp>,
) -> impl IntoElement {
    let mut row = h_flex().gap_1();
    for choice in InstanceChoice::ALL {
        let selected = current == choice;
        row = row.child(understated_pill(
            ("instance-pill", choice as usize),
            choice.label(),
            selected,
            is_running,
            surface,
            cx.listener(move |this, _event, window, cx| {
                this.select_instance(choice, window, cx);
            }),
        ));
    }

    v_flex()
        .gap_1()
        .child(
            div()
                .text_xs()
                .text_color(surface.text_muted)
                .child("Dataset"),
        )
        .child(row)
}

fn render_clustering_pills(
    current: ClusterMethod,
    is_running: bool,
    surface: &StudioSurface,
    cx: &mut Context<StudioApp>,
) -> impl IntoElement {
    let mut row = h_flex().gap_1();
    for method in ClusterMethod::ALL {
        let selected = current == method;
        row = row.child(understated_pill(
            ("method-pill", method as usize),
            method.label(),
            selected,
            is_running,
            surface,
            cx.listener(move |this, _event, _window, cx| {
                this.set_cluster_method(method, cx);
            }),
        ));
    }

    v_flex()
        .gap_1()
        .child(
            div()
                .text_xs()
                .text_color(surface.text_muted)
                .child("Clustering Method"),
        )
        .child(row)
}

fn understated_pill(
    id: (&'static str, usize),
    label: &'static str,
    selected: bool,
    disabled: bool,
    surface: &StudioSurface,
    on_click: impl Fn(&gpui_kit::ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
) -> impl IntoElement {
    let panel_hover = surface.panel_hover;
    let text_primary = surface.text_primary;
    let mut pill = div()
        .id(id)
        .flex_1()
        .px_2()
        .py_1()
        .rounded_lg()
        .border_1()
        .text_xs()
        .text_center()
        .truncate();

    if selected {
        pill = pill
            .bg(surface.accent_soft)
            .border_color(surface.accent_border)
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(surface.accent);
    } else {
        pill = pill
            .bg(surface.panel_subtle)
            .border_color(gpui_kit::Hsla::transparent_black())
            .font_weight(FontWeight::MEDIUM)
            .text_color(if disabled {
                surface.text_muted
            } else {
                surface.text_secondary
            });
    }

    if !disabled {
        pill = pill
            .cursor_pointer()
            .hover(move |s| {
                if selected {
                    s
                } else {
                    s.bg(panel_hover).text_color(text_primary)
                }
            })
            .on_click(on_click);
    }

    pill.child(label)
}

fn render_beta_control(
    app: &StudioApp,
    beta: i32,
    is_running: bool,
    surface: &StudioSurface,
    cx: &mut Context<StudioApp>,
) -> impl IntoElement {
    v_flex()
        .gap_1()
        .child(
            h_flex()
                .justify_between()
                .items_center()
                .child(
                    div()
                        .text_xs()
                        .text_color(surface.text_secondary)
                        .child("Priority Tolerance (β)"),
                )
                .child(
                    h_flex()
                        .gap_1()
                        .items_center()
                        .child(ghost_stepper_btn(
                            "beta-minus",
                            "−",
                            is_running || beta <= 0,
                            surface,
                            cx.listener(|this, _event, window, cx| {
                                this.step_priority_beta(-1, window, cx);
                            }),
                        ))
                        .child(
                            div()
                                .min_w(px(20.0))
                                .text_center()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(surface.text_primary)
                                .child(format!("{beta}")),
                        )
                        .child(ghost_stepper_btn(
                            "beta-plus",
                            "+",
                            is_running || beta >= 25,
                            surface,
                            cx.listener(|this, _event, window, cx| {
                                this.step_priority_beta(1, window, cx);
                            }),
                        )),
                ),
        )
        .child(Slider::new(app.slider_beta()).disabled(is_running))
}

fn render_iterations_control(
    app: &StudioApp,
    iterations: usize,
    is_running: bool,
    surface: &StudioSurface,
) -> impl IntoElement {
    v_flex()
        .gap_1()
        .child(
            h_flex()
                .justify_between()
                .items_center()
                .child(
                    div()
                        .text_xs()
                        .text_color(surface.text_secondary)
                        .child("VNS Iterations"),
                )
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(surface.text_primary)
                        .child(format!("{iterations}")),
                ),
        )
        .child(Slider::new(app.slider_iterations()).disabled(is_running))
}

fn render_rule_switches(
    params: &RunParams,
    is_running: bool,
    surface: &StudioSurface,
    cx: &mut Context<StudioApp>,
) -> impl IntoElement {
    v_flex()
        .gap_2()
        .child(
            h_flex()
                .justify_between()
                .items_center()
                .child(
                    div()
                        .text_xs()
                        .text_color(surface.text_secondary)
                        .child("Neighbour-Cells Rule"),
                )
                .child(
                    Switch::new("switch-neighbor-cells")
                        .small()
                        .disabled(is_running)
                        .checked(params.neighbor_cells)
                        .on_change(cx.listener(|this, checked, _window, cx| {
                            this.set_neighbor_cells(*checked, cx);
                        })),
                ),
        )
        .child(
            h_flex()
                .justify_between()
                .items_center()
                .child(
                    div()
                        .text_xs()
                        .text_color(surface.text_secondary)
                        .child("Enforce All Tiers"),
                )
                .child(
                    Switch::new("switch-all-priorities")
                        .small()
                        .disabled(is_running)
                        .checked(params.all_priorities)
                        .on_change(cx.listener(|this, checked, _window, cx| {
                            this.set_all_priorities(*checked, cx);
                        })),
                ),
        )
}

fn render_primary_cta(
    status: &SolverStatus,
    has_solution: bool,
    has_instance: bool,
    surface: &StudioSurface,
    cx: &mut Context<StudioApp>,
) -> impl IntoElement {
    if let SolverStatus::Running {
        iteration,
        max_iterations,
        ..
    } = status
    {
        let danger_hover = surface.danger.alpha(0.24);
        return div()
            .id("stop-solver-btn")
            .w_full()
            .h(px(38.0))
            .rounded_lg()
            .bg(surface.danger_soft)
            .border_1()
            .border_color(surface.danger.alpha(0.5))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .hover(move |s| s.bg(danger_hover))
            .on_click(cx.listener(|this, _event, _window, cx| {
                this.stop_optimization(cx);
            }))
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(surface.danger)
                    .child(format!(
                        "Stop Solver  ·  iter {iteration} / {max_iterations}"
                    )),
            )
            .into_any_element();
    }

    let label = if has_solution {
        "Re-Optimize"
    } else {
        "Optimize Network"
    };
    let accent_hover = surface.accent_hover;

    let mut btn = div()
        .id("run-solver-btn")
        .w_full()
        .h(px(38.0))
        .rounded_lg()
        .flex()
        .items_center()
        .justify_center();

    if has_instance {
        btn = btn
            .bg(surface.accent)
            .cursor_pointer()
            .hover(move |s| s.bg(accent_hover))
            .on_click(cx.listener(|this, _event, window, cx| {
                this.start_optimization(window, cx);
            }));
    } else {
        btn = btn.bg(surface.panel_subtle);
    }

    btn.child(
        div()
            .text_xs()
            .font_weight(FontWeight::BOLD)
            .text_color(if has_instance {
                surface.accent_fg
            } else {
                surface.text_muted
            })
            .child(label),
    )
    .into_any_element()
}
