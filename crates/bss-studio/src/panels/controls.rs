use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::slider::Slider;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{h_flex, v_flex, ActiveTheme as _, Disableable as _, Sizable as _};
use gpui_kit::StatefulInteractiveElement as _;
use gpui_kit::{
    div, px, Context, InteractiveElement as _, IntoElement, ParentElement as _, Styled as _, Window,
};

use crate::app::StudioApp;
use crate::state::{ClusterMethod, InstanceChoice, SolverStatus, STUDIO_PRESETS};
use crate::theme::MapColorMode;

/// Renders the left optimization control sidebar (~300px, scrollable).
pub fn render_controls_sidebar(
    app: &StudioApp,
    _window: &mut Window,
    cx: &mut Context<StudioApp>,
) -> impl IntoElement {
    let theme = cx.theme();
    let is_running = matches!(app.solver_status(), SolverStatus::Running { .. });
    let has_solution = app.latest_snapshot().is_some();
    let has_instance = app.loaded_instance().is_some();

    v_flex()
        .w(px(308.0))
        .h_full()
        .min_h_0()
        .flex_shrink_0()
        .overflow_hidden()
        .bg(theme.sidebar)
        .border_r_1()
        .border_color(theme.sidebar_border)
        .child(
            v_flex()
                .flex_1()
                .min_h_0()
                .overflow_y_scrollbar()
                .id("studio-controls-scroll")
                .p_2p5()
                .gap_2p5()
                .child(render_presets_section(app, cx))
                .child(section_divider(cx))
                .child(render_dataset_section(app, is_running, cx))
                .child(section_divider(cx))
                .child(render_parameters_section(app, is_running, cx))
                .child(section_divider(cx))
                .child(render_map_layers_section(app, cx)),
        )
        .child(render_action_bar(
            app,
            is_running,
            has_solution,
            has_instance,
            cx,
        ))
}

fn section_title(title: &str, cx: &Context<StudioApp>) -> impl IntoElement {
    div()
        .text_xs()
        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
        .text_color(cx.theme().muted_foreground)
        .child(title.to_uppercase())
}

fn section_divider(cx: &Context<StudioApp>) -> impl IntoElement {
    div().h(px(1.0)).w_full().bg(cx.theme().border)
}

fn render_presets_section(app: &StudioApp, cx: &mut Context<StudioApp>) -> impl IntoElement {
    let active_idx = app.active_preset_idx();
    let theme = cx.theme();
    let border_normal = theme.border;
    let border_active = theme.primary;
    let bg_active = theme.primary.alpha(0.14);
    let bg_normal = theme.secondary.alpha(0.45);
    let fg_normal = theme.foreground;
    let fg_muted = theme.muted_foreground;

    let mut list = v_flex().gap_1();
    for (idx, preset) in STUDIO_PRESETS.iter().enumerate() {
        let is_selected = active_idx == Some(idx);
        list = list.child(
            div()
                .id(("preset-pill", idx))
                .px_2p5()
                .py_1()
                .rounded_md()
                .border_1()
                .border_color(if is_selected {
                    border_active
                } else {
                    border_normal
                })
                .bg(if is_selected { bg_active } else { bg_normal })
                .cursor_pointer()
                .on_click(cx.listener(move |this, _event, window, cx| {
                    this.apply_preset(idx, window, cx);
                }))
                .child(
                    v_flex()
                        .gap_0p5()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                .text_color(fg_normal)
                                .child(preset.name),
                        )
                        .child(div().text_xs().text_color(fg_muted).child(preset.subtitle)),
                ),
        );
    }

    v_flex()
        .gap_1p5()
        .child(section_title("Curated Presets", cx))
        .child(list)
}

fn render_dataset_section(
    app: &StudioApp,
    is_running: bool,
    cx: &mut Context<StudioApp>,
) -> impl IntoElement {
    let current = app.params().instance;
    let mut row = h_flex().gap_1p5();

    for choice in InstanceChoice::ALL {
        let selected = current == choice;
        let btn = Button::new(("instance-btn", choice as usize))
            .xsmall()
            .flex_1()
            .disabled(is_running)
            .label(choice.label())
            .on_click(cx.listener(move |this, _event, window, cx| {
                this.select_instance(choice, window, cx);
            }));
        let btn = if selected {
            btn.primary()
        } else {
            btn.outline()
        };
        row = row.child(btn);
    }

    v_flex()
        .gap_1p5()
        .child(section_title("Dataset", cx))
        .child(row)
        .child(
            div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(current.description()),
        )
}

fn render_parameters_section(
    app: &StudioApp,
    is_running: bool,
    cx: &mut Context<StudioApp>,
) -> impl IntoElement {
    let params = app.params();
    let max_k = app
        .loaded_instance()
        .map_or(40, |inst| inst.stations.len().min(60));

    v_flex()
        .gap_2()
        .child(section_title("Optimization Parameters", cx))
        .child(render_k_control(
            app,
            params.num_clusters,
            max_k,
            is_running,
            cx,
        ))
        .child(render_alpha_control(
            app,
            params.balance_alpha,
            is_running,
            cx,
        ))
        .child(render_beta_control(
            app,
            params.priority_beta,
            is_running,
            cx,
        ))
        .child(render_iterations_control(
            app,
            params.max_iterations,
            is_running,
            cx,
        ))
        .child(render_clustering_and_rules(params, is_running, cx))
}

fn render_clustering_and_rules(
    params: &crate::state::RunParams,
    is_running: bool,
    cx: &mut Context<StudioApp>,
) -> impl IntoElement {
    let mut method_row = h_flex().gap_1p5();
    for method in ClusterMethod::ALL {
        let selected = params.method == method;
        let btn = Button::new(("method-btn", method as usize))
            .xsmall()
            .flex_1()
            .disabled(is_running)
            .label(method.label())
            .on_click(cx.listener(move |this, _event, _window, cx| {
                this.set_cluster_method(method, cx);
            }));
        let btn = if selected {
            btn.primary()
        } else {
            btn.outline()
        };
        method_row = method_row.child(btn);
    }

    v_flex()
        .gap_2()
        .child(
            v_flex()
                .gap_1()
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child("Spatial Clustering"),
                )
                .child(method_row),
        )
        .child(
            h_flex()
                .justify_between()
                .items_center()
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().foreground)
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
                        .text_color(cx.theme().foreground)
                        .child("Enforce All Priority Tiers"),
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

fn render_k_control(
    app: &StudioApp,
    num_clusters: usize,
    max_k: usize,
    is_running: bool,
    cx: &mut Context<StudioApp>,
) -> impl IntoElement {
    let fg = cx.theme().foreground;
    v_flex()
        .gap_1()
        .child(
            h_flex()
                .justify_between()
                .items_center()
                .child(div().text_xs().text_color(fg).child("Districts (K)"))
                .child(
                    h_flex()
                        .gap_1()
                        .items_center()
                        .child(
                            Button::new("k-minus")
                                .xsmall()
                                .outline()
                                .disabled(is_running || num_clusters <= 2)
                                .label("-")
                                .on_click(cx.listener(|this, _event, window, cx| {
                                    this.step_num_clusters(-1, window, cx);
                                })),
                        )
                        .child(
                            div()
                                .px_2()
                                .text_xs()
                                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                .text_color(fg)
                                .child(format!("{num_clusters}")),
                        )
                        .child(
                            Button::new("k-plus")
                                .xsmall()
                                .outline()
                                .disabled(is_running || num_clusters >= max_k)
                                .label("+")
                                .on_click(cx.listener(|this, _event, window, cx| {
                                    this.step_num_clusters(1, window, cx);
                                })),
                        ),
                ),
        )
        .child(Slider::new(app.slider_k()).disabled(is_running))
}

fn render_alpha_control(
    app: &StudioApp,
    alpha: f64,
    is_running: bool,
    cx: &mut Context<StudioApp>,
) -> impl IntoElement {
    let fg = cx.theme().foreground;
    v_flex()
        .gap_1()
        .child(
            h_flex()
                .justify_between()
                .items_center()
                .child(div().text_xs().text_color(fg).child("Balance Ratio (α)"))
                .child(
                    div()
                        .text_xs()
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .text_color(fg)
                        .child(format!("{alpha:.2}")),
                ),
        )
        .child(Slider::new(app.slider_alpha()).disabled(is_running))
}

fn render_beta_control(
    app: &StudioApp,
    beta: i32,
    is_running: bool,
    cx: &mut Context<StudioApp>,
) -> impl IntoElement {
    let fg = cx.theme().foreground;
    v_flex()
        .gap_1()
        .child(
            h_flex()
                .justify_between()
                .items_center()
                .child(
                    div()
                        .text_xs()
                        .text_color(fg)
                        .child("Priority Tolerance (β)"),
                )
                .child(
                    h_flex()
                        .gap_1()
                        .items_center()
                        .child(
                            Button::new("beta-minus")
                                .xsmall()
                                .outline()
                                .disabled(is_running || beta <= 0)
                                .label("-")
                                .on_click(cx.listener(|this, _event, window, cx| {
                                    this.step_priority_beta(-1, window, cx);
                                })),
                        )
                        .child(
                            div()
                                .px_2()
                                .text_xs()
                                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                .text_color(fg)
                                .child(format!("{beta}")),
                        )
                        .child(
                            Button::new("beta-plus")
                                .xsmall()
                                .outline()
                                .disabled(is_running || beta >= 25)
                                .label("+")
                                .on_click(cx.listener(|this, _event, window, cx| {
                                    this.step_priority_beta(1, window, cx);
                                })),
                        ),
                ),
        )
        .child(Slider::new(app.slider_beta()).disabled(is_running))
}

fn render_iterations_control(
    app: &StudioApp,
    iterations: usize,
    is_running: bool,
    cx: &mut Context<StudioApp>,
) -> impl IntoElement {
    let fg = cx.theme().foreground;
    v_flex()
        .gap_1()
        .child(
            h_flex()
                .justify_between()
                .items_center()
                .child(div().text_xs().text_color(fg).child("VNS Iterations"))
                .child(
                    div()
                        .text_xs()
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .text_color(fg)
                        .child(format!("{iterations}")),
                ),
        )
        .child(Slider::new(app.slider_iterations()).disabled(is_running))
}

fn render_map_layers_section(app: &StudioApp, cx: &mut Context<StudioApp>) -> impl IntoElement {
    let modes = [
        (MapColorMode::District, "District"),
        (MapColorMode::Priority, "Priority"),
        (MapColorMode::NetFlow, "Net Flow"),
    ];

    let mut mode_row = h_flex().gap_1p5();
    for (idx, (mode, label)) in modes.into_iter().enumerate() {
        let selected = app.color_mode() == mode;
        let btn = Button::new(("color-mode-btn", idx))
            .xsmall()
            .flex_1()
            .label(label)
            .on_click(cx.listener(move |this, _event, _window, cx| {
                this.set_color_mode(mode, cx);
            }));
        let btn = if selected {
            btn.primary()
        } else {
            btn.outline()
        };
        mode_row = mode_row.child(btn);
    }

    let fg = cx.theme().foreground;
    v_flex()
        .gap_2()
        .child(section_title("Map Layers", cx))
        .child(mode_row)
        .child(
            h_flex()
                .justify_between()
                .items_center()
                .child(div().text_xs().text_color(fg).child("District Hulls"))
                .child(
                    Switch::new("switch-hulls")
                        .small()
                        .checked(app.show_hulls())
                        .on_change(cx.listener(|this, checked, _window, cx| {
                            this.set_show_hulls(*checked, cx);
                        })),
                ),
        )
        .child(
            h_flex()
                .justify_between()
                .items_center()
                .child(div().text_xs().text_color(fg).child("Assignment Spokes"))
                .child(
                    Switch::new("switch-spokes")
                        .small()
                        .checked(app.show_spokes())
                        .on_change(cx.listener(|this, checked, _window, cx| {
                            this.set_show_spokes(*checked, cx);
                        })),
                ),
        )
        .child(
            h_flex()
                .justify_between()
                .items_center()
                .child(div().text_xs().text_color(fg).child("CDMX Labels"))
                .child(
                    Switch::new("switch-labels")
                        .small()
                        .checked(app.show_labels())
                        .on_change(cx.listener(|this, checked, _window, cx| {
                            this.set_show_labels(*checked, cx);
                        })),
                ),
        )
        .child(
            Button::new("reset-view-btn")
                .xsmall()
                .outline()
                .w_full()
                .label("Reset Map View")
                .on_click(cx.listener(|this, _event, _window, cx| {
                    this.reset_map_view(cx);
                })),
        )
}

fn render_action_bar(
    app: &StudioApp,
    is_running: bool,
    has_solution: bool,
    has_instance: bool,
    cx: &mut Context<StudioApp>,
) -> impl IntoElement {
    let theme = cx.theme();
    let run_btn = if is_running {
        Button::new("stop-solver-btn")
            .danger()
            .w_full()
            .label("Stop Solver")
            .on_click(cx.listener(|this, _event, _window, cx| {
                this.stop_optimization(cx);
            }))
    } else {
        Button::new("run-solver-btn")
            .primary()
            .w_full()
            .disabled(!has_instance)
            .label("Run Optimization")
            .on_click(cx.listener(|this, _event, window, cx| {
                this.start_optimization(window, cx);
            }))
    };

    let export_btn = Button::new("export-geojson-btn")
        .outline()
        .small()
        .w_full()
        .disabled(!has_solution)
        .label("Export GeoJSON")
        .on_click(cx.listener(|this, _event, _window, cx| {
            this.export_geojson(cx);
        }));

    let notice_el = app.export_notice().map(|notice| match notice {
        Ok(msg) => div()
            .px_2()
            .py_1()
            .rounded_sm()
            .bg(theme.success.alpha(0.15))
            .border_1()
            .border_color(theme.success.alpha(0.5))
            .text_xs()
            .text_color(theme.success)
            .child(msg.clone()),
        Err(err) => div()
            .px_2()
            .py_1()
            .rounded_sm()
            .bg(theme.danger.alpha(0.15))
            .border_1()
            .border_color(theme.danger.alpha(0.5))
            .text_xs()
            .text_color(theme.danger)
            .child(err.clone()),
    });

    v_flex()
        .flex_shrink_0()
        .p_2p5()
        .gap_1p5()
        .border_t_1()
        .border_color(theme.sidebar_border)
        .bg(theme.sidebar)
        .child(run_btn)
        .child(export_btn)
        .children(notice_el)
}
