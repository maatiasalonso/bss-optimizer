use std::path::PathBuf;
use std::sync::Arc;

use gpui_kit::component::slider::{SliderEvent, SliderState};
use gpui_kit::component::{h_flex, v_flex, Theme, ThemeMode};
use gpui_kit::{
    div, px, AnyElement, AppContext as _, Context, Entity, FontWeight, InteractiveElement as _,
    IntoElement, MouseButton, ParentElement as _, Render, StatefulInteractiveElement as _,
    Styled as _, Subscription, Task, Window,
};

use crate::map::{MapCanvasEvent, MapCanvasView, MapRenderData};
use crate::panels::benchmarks::render_benchmark_explorer;
use crate::panels::controls::render_floating_controls;
use crate::panels::metrics::{format_thousands, render_floating_insights, truncate_label};
use crate::state::{
    export_studio_geojson, resolve_workspace_root, BenchmarkExplorerData, ClusterMethod,
    InstanceChoice, LiveRunSnapshot, LoadedInstance, RunOutcome, RunParams, SolverController,
    SolverStatus, STUDIO_GEOJSON_FILENAME, STUDIO_PRESETS,
};
use crate::theme::{MapColorMode, StudioSurface};

/// Top-level workspace tab in BSS Studio.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StudioTab {
    #[default]
    LiveStudio,
    BenchmarkExplorer,
}

/// Instance filter on the Benchmark Explorer tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BenchmarkInstanceFilter {
    #[default]
    All,
    Ecobici452,
    PtV1,
    PtV2,
}

/// Metric plotted in the Benchmark Explorer bar chart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BenchmarkMetric {
    #[default]
    ObjectiveDistance,
    RuntimeSeconds,
}

/// Optional startup flags parsed from CLI arguments for demos and visual checks.
#[derive(Debug, Clone, Copy, Default)]
// Reason: `LaunchOptions` maps independent boolean CLI flags for startup states.
#[allow(clippy::struct_excessive_bools)]
pub struct LaunchOptions {
    pub initial_tab: StudioTab,
    pub light_mode: bool,
    pub auto_demo: bool,
    pub preset_index: Option<usize>,
    pub zen_mode: bool,
    pub show_advanced: bool,
}

/// Root GPUI view entity coordinating the Live Optimizer Studio and Benchmark Explorer.
#[derive(Debug)]
// Reason: `StudioApp` tracks independent UI appearance, HUD visibility, and map layer toggles.
#[allow(clippy::struct_excessive_bools)]
pub struct StudioApp {
    workspace_root: PathBuf,
    active_tab: StudioTab,
    is_dark: bool,
    zen_mode: bool,
    controls_collapsed: bool,
    show_advanced: bool,
    insights_open: bool,
    params: RunParams,
    active_preset_idx: Option<usize>,
    loaded_instance: Option<LoadedInstance>,
    load_error: Option<String>,
    benchmark_data: Result<BenchmarkExplorerData, String>,
    benchmark_instance_filter: BenchmarkInstanceFilter,
    benchmark_metric: BenchmarkMetric,
    map_canvas: Entity<MapCanvasView>,
    solver_controller: SolverController,
    solver_status: SolverStatus,
    latest_snapshot: Option<LiveRunSnapshot>,
    selected_district: Option<usize>,
    selected_station: Option<usize>,
    export_notice: Option<Result<String, String>>,
    color_mode: MapColorMode,
    show_hulls: bool,
    show_spokes: bool,
    show_labels: bool,
    slider_k: Entity<SliderState>,
    slider_alpha: Entity<SliderState>,
    slider_beta: Entity<SliderState>,
    slider_iterations: Entity<SliderState>,
    _subscriptions: Vec<Subscription>,
    _snapshot_task: Task<()>,
    active_run_task: Option<Task<()>>,
}

impl StudioApp {
    /// Initializes [`StudioApp`], loads the initial instance & benchmark artifacts,
    /// and starts the coalesced snapshot listener.
    #[allow(clippy::cast_precision_loss, clippy::too_many_lines)]
    pub fn new(window: &mut Window, cx: &mut Context<Self>, launch: LaunchOptions) -> Self {
        let workspace_root = resolve_workspace_root();
        let preset_idx = launch
            .preset_index
            .filter(|&idx| idx < STUDIO_PRESETS.len())
            .unwrap_or(0);
        let mut params = STUDIO_PRESETS[preset_idx].params.clone();
        if launch.auto_demo {
            params.max_iterations = params.max_iterations.min(8);
        }

        let is_dark = !launch.light_mode;
        let (loaded_instance, load_error) =
            match LoadedInstance::load(&workspace_root, params.instance) {
                Ok(inst) => (Some(inst), None),
                Err(err) => (None, Some(err)),
            };

        let benchmark_data = BenchmarkExplorerData::load_from_workspace(&workspace_root);

        let initial_stations = loaded_instance
            .as_ref()
            .map_or_default(|inst| Arc::clone(&inst.stations));

        let map_canvas = cx.new(|_| {
            MapCanvasView::new(MapRenderData {
                stations: initial_stations,
                solution: None,
                color_mode: MapColorMode::District,
                selected_district: None,
                hovered_station: None,
                show_spokes: true,
                show_hulls: true,
                show_labels: true,
                is_dark,
            })
        });

        let max_k = loaded_instance
            .as_ref()
            .map_or(40.0, |inst| (inst.stations.len().min(60)) as f32);
        let slider_k = cx.new(|_| {
            SliderState::new()
                .min(2.0)
                .max(max_k)
                .step(1.0)
                .default_value(params.num_clusters as f32)
        });
        let slider_alpha = cx.new(|_| {
            #[allow(clippy::cast_possible_truncation)]
            let default_alpha = params.balance_alpha as f32;
            SliderState::new()
                .min(0.05)
                .max(0.80)
                .step(0.05)
                .default_value(default_alpha)
        });
        let slider_beta = cx.new(|_| {
            SliderState::new()
                .min(0.0)
                .max(25.0)
                .step(1.0)
                .default_value(params.priority_beta as f32)
        });
        let slider_iterations = cx.new(|_| {
            SliderState::new()
                .min(1.0)
                .max(100.0)
                .step(1.0)
                .default_value(params.max_iterations as f32)
        });

        let solver_controller = SolverController::new();
        let snapshot_rx = solver_controller.snapshot_channel();
        let snapshot_task = cx.spawn_in(window, async move |this, cx| {
            while let Some(snapshot) = snapshot_rx.recv().await {
                let keep_going = this
                    .update_in(cx, |app, window, cx| {
                        app.handle_snapshot(snapshot, cx);
                        window.refresh();
                    })
                    .is_ok();
                if !keep_going {
                    break;
                }
            }
        });

        let mut subscriptions = Vec::with_capacity(5);
        subscriptions.push(
            cx.subscribe(
                &map_canvas,
                |this, _, event: &MapCanvasEvent, cx| match event {
                    MapCanvasEvent::DistrictSelected(district) => {
                        this.selected_district = *district;
                        if district.is_some() {
                            this.insights_open = true;
                        }
                        cx.notify();
                    }
                    MapCanvasEvent::StationSelected(station) => {
                        this.selected_station = *station;
                        if station.is_some() {
                            this.insights_open = true;
                        }
                        cx.notify();
                    }
                },
            ),
        );
        subscriptions.push(cx.subscribe(&slider_k, |this, _, event: &SliderEvent, cx| {
            let (SliderEvent::Change(val) | SliderEvent::Release(val)) = event;
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let next_k = (val.start().round().max(2.0)) as usize;
            if this.params.num_clusters != next_k {
                this.params.num_clusters = next_k;
                this.active_preset_idx = None;
                cx.notify();
            }
        }));
        subscriptions.push(
            cx.subscribe(&slider_alpha, |this, _, event: &SliderEvent, cx| {
                let (SliderEvent::Change(val) | SliderEvent::Release(val)) = event;
                let next_alpha = (f64::from(val.start()) * 20.0).round() / 20.0;
                if (this.params.balance_alpha - next_alpha).abs() > 1e-6 {
                    this.params.balance_alpha = next_alpha.clamp(0.05, 0.80);
                    this.active_preset_idx = None;
                    cx.notify();
                }
            }),
        );
        subscriptions.push(
            cx.subscribe(&slider_beta, |this, _, event: &SliderEvent, cx| {
                let (SliderEvent::Change(val) | SliderEvent::Release(val)) = event;
                #[allow(clippy::cast_possible_truncation)]
                let next_beta = (val.start().round().clamp(0.0, 25.0)) as i32;
                if this.params.priority_beta != next_beta {
                    this.params.priority_beta = next_beta;
                    this.active_preset_idx = None;
                    cx.notify();
                }
            }),
        );
        subscriptions.push(
            cx.subscribe(&slider_iterations, |this, _, event: &SliderEvent, cx| {
                let (SliderEvent::Change(val) | SliderEvent::Release(val)) = event;
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let next_iters = (val.start().round().clamp(1.0, 100.0)) as usize;
                if this.params.max_iterations != next_iters {
                    this.params.max_iterations = next_iters;
                    this.active_preset_idx = None;
                    cx.notify();
                }
            }),
        );

        let app = Self {
            workspace_root,
            active_tab: launch.initial_tab,
            is_dark,
            zen_mode: launch.zen_mode,
            controls_collapsed: false,
            show_advanced: launch.show_advanced,
            insights_open: false,
            params,
            active_preset_idx: Some(preset_idx),
            loaded_instance,
            load_error,
            benchmark_data,
            benchmark_instance_filter: BenchmarkInstanceFilter::All,
            benchmark_metric: BenchmarkMetric::ObjectiveDistance,
            map_canvas,
            solver_controller,
            solver_status: SolverStatus::Idle,
            latest_snapshot: None,
            selected_district: None,
            selected_station: None,
            export_notice: None,
            color_mode: MapColorMode::District,
            show_hulls: true,
            show_spokes: true,
            show_labels: true,
            slider_k,
            slider_alpha,
            slider_beta,
            slider_iterations,
            _subscriptions: subscriptions,
            _snapshot_task: snapshot_task,
            active_run_task: None,
        };

        if launch.auto_demo && app.loaded_instance.is_some() {
            // Defer until StudioApp is inserted in App and bound to this window.
            cx.defer_in(window, |app, window, cx| {
                app.start_optimization(window, cx);
            });
        }

        app
    }

    /// Whether the studio is currently rendered in dark mode.
    #[must_use]
    pub const fn is_dark(&self) -> bool {
        self.is_dark
    }

    /// Active top-level workspace tab.
    #[must_use]
    pub const fn active_tab(&self) -> StudioTab {
        self.active_tab
    }

    /// Whether Zen / Presentation mode is active.
    #[must_use]
    pub const fn zen_mode(&self) -> bool {
        self.zen_mode
    }

    /// Whether the left Launch & Controls card is collapsed to a pill.
    #[must_use]
    pub const fn controls_collapsed(&self) -> bool {
        self.controls_collapsed
    }

    /// Whether the advanced `Solver & Constraints` section is expanded.
    #[must_use]
    pub const fn show_advanced(&self) -> bool {
        self.show_advanced
    }

    /// Whether the right Run Insights drawer is open.
    #[must_use]
    pub const fn insights_open(&self) -> bool {
        self.insights_open
    }

    /// Current optimization parameters.
    #[must_use]
    pub const fn params(&self) -> &RunParams {
        &self.params
    }

    /// Index of the active preset if parameters still match it.
    #[must_use]
    pub const fn active_preset_idx(&self) -> Option<usize> {
        self.active_preset_idx
    }

    /// Loaded instance data, if available.
    #[must_use]
    pub const fn loaded_instance(&self) -> Option<&LoadedInstance> {
        self.loaded_instance.as_ref()
    }

    /// Current optimizer status.
    #[must_use]
    pub const fn solver_status(&self) -> &SolverStatus {
        &self.solver_status
    }

    /// Latest accepted optimization snapshot.
    #[must_use]
    pub const fn latest_snapshot(&self) -> Option<&LiveRunSnapshot> {
        self.latest_snapshot.as_ref()
    }

    /// Currently selected district index.
    #[must_use]
    pub const fn selected_district(&self) -> Option<usize> {
        self.selected_district
    }

    /// Currently selected station index.
    #[must_use]
    pub const fn selected_station(&self) -> Option<usize> {
        self.selected_station
    }

    /// Current `GeoJSON` export status banner, if any.
    #[must_use]
    pub const fn export_notice(&self) -> Option<&Result<String, String>> {
        self.export_notice.as_ref()
    }

    /// Active map color mode.
    #[must_use]
    pub const fn color_mode(&self) -> MapColorMode {
        self.color_mode
    }

    /// Whether district convex hulls are shown on the map.
    #[must_use]
    pub const fn show_hulls(&self) -> bool {
        self.show_hulls
    }

    /// Whether hub assignment spokes are shown on the map.
    #[must_use]
    pub const fn show_spokes(&self) -> bool {
        self.show_spokes
    }

    /// Whether CDMX neighborhood labels are shown on the map.
    #[must_use]
    pub const fn show_labels(&self) -> bool {
        self.show_labels
    }

    /// Slider entity for `K`.
    #[must_use]
    pub const fn slider_k(&self) -> &Entity<SliderState> {
        &self.slider_k
    }

    /// Slider entity for balance ratio `alpha`.
    #[must_use]
    pub const fn slider_alpha(&self) -> &Entity<SliderState> {
        &self.slider_alpha
    }

    /// Slider entity for priority tolerance `beta`.
    #[must_use]
    pub const fn slider_beta(&self) -> &Entity<SliderState> {
        &self.slider_beta
    }

    /// Slider entity for VNS iteration count.
    #[must_use]
    pub const fn slider_iterations(&self) -> &Entity<SliderState> {
        &self.slider_iterations
    }

    /// Loaded benchmark comparison artifacts or error string.
    pub const fn benchmark_data(&self) -> Result<&BenchmarkExplorerData, &String> {
        self.benchmark_data.as_ref()
    }

    /// Current Benchmark Explorer instance filter.
    #[must_use]
    pub const fn benchmark_instance_filter(&self) -> BenchmarkInstanceFilter {
        self.benchmark_instance_filter
    }

    /// Current Benchmark Explorer plotted metric.
    #[must_use]
    pub const fn benchmark_metric(&self) -> BenchmarkMetric {
        self.benchmark_metric
    }

    /// Switches between `LiveStudio` and `BenchmarkExplorer`.
    pub fn set_active_tab(&mut self, tab: StudioTab, cx: &mut Context<Self>) {
        if self.active_tab != tab {
            self.active_tab = tab;
            cx.notify();
        }
    }

    /// Toggles Zen / Presentation mode, hiding auxiliary HUD cards cleanly.
    pub fn toggle_zen_mode(&mut self, cx: &mut Context<Self>) {
        self.zen_mode = !self.zen_mode;
        cx.notify();
    }

    /// Toggles collapsing the left Launch & Controls card into a compact pill.
    pub fn toggle_controls_collapsed(&mut self, cx: &mut Context<Self>) {
        self.controls_collapsed = !self.controls_collapsed;
        cx.notify();
    }

    /// Toggles the advanced `Solver & Constraints` disclosure section.
    pub fn toggle_show_advanced(&mut self, cx: &mut Context<Self>) {
        self.show_advanced = !self.show_advanced;
        cx.notify();
    }

    /// Opens or closes the floating right Run Insights drawer.
    pub fn set_insights_open(&mut self, open: bool, cx: &mut Context<Self>) {
        self.insights_open = open;
        cx.notify();
    }

    /// Applies one of the curated [`STUDIO_PRESETS`], reloading the instance if needed.
    pub fn apply_preset(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(preset) = STUDIO_PRESETS.get(index) else {
            return;
        };
        let prev_instance = self.params.instance;
        self.solver_controller.cancel_active();
        self.active_run_task = None;
        self.params = preset.params.clone();
        self.active_preset_idx = Some(index);
        self.export_notice = None;

        if self.params.instance != prev_instance || self.loaded_instance.is_none() {
            self.reload_instance(self.params.instance);
        } else {
            self.latest_snapshot = None;
            self.selected_district = None;
            self.selected_station = None;
            self.solver_status = SolverStatus::Idle;
        }

        self.sync_sliders_to_params(window, cx);
        self.sync_map_canvas(cx);
        cx.notify();
    }

    /// Switches the active dataset instance and resets `K` to its natural default.
    pub fn select_instance(
        &mut self,
        choice: InstanceChoice,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.params.instance == choice && self.loaded_instance.is_some() {
            return;
        }
        self.solver_controller.cancel_active();
        self.active_run_task = None;
        self.params.instance = choice;
        self.params.num_clusters = choice.default_num_clusters();
        self.active_preset_idx = None;
        self.export_notice = None;

        self.reload_instance(choice);
        self.sync_sliders_to_params(window, cx);
        self.sync_map_canvas(cx);
        cx.notify();
    }

    /// Steps district count `K` by `delta`.
    pub fn step_num_clusters(&mut self, delta: isize, window: &mut Window, cx: &mut Context<Self>) {
        let max_k = self
            .loaded_instance
            .as_ref()
            .map_or(40, |inst| inst.stations.len().min(60));
        let next = self
            .params
            .num_clusters
            .saturating_add_signed(delta)
            .clamp(2, max_k);
        if next != self.params.num_clusters {
            self.params.num_clusters = next;
            self.active_preset_idx = None;
            #[allow(clippy::cast_precision_loss)]
            self.slider_k
                .update(cx, |s, cx| s.set_value(next as f32, window, cx));
            cx.notify();
        }
    }

    /// Steps priority tolerance `beta` by `delta`.
    pub fn step_priority_beta(&mut self, delta: i32, window: &mut Window, cx: &mut Context<Self>) {
        let next = (self.params.priority_beta + delta).clamp(0, 25);
        if next != self.params.priority_beta {
            self.params.priority_beta = next;
            self.active_preset_idx = None;
            #[allow(clippy::cast_precision_loss)]
            self.slider_beta
                .update(cx, |s, cx| s.set_value(next as f32, window, cx));
            cx.notify();
        }
    }

    /// Selects the spatial clustering algorithm.
    pub fn set_cluster_method(&mut self, method: ClusterMethod, cx: &mut Context<Self>) {
        self.params.method = method;
        self.active_preset_idx = None;
        cx.notify();
    }

    /// Toggles the paper's neighbour-cell restriction.
    pub fn set_neighbor_cells(&mut self, enabled: bool, cx: &mut Context<Self>) {
        self.params.neighbor_cells = enabled;
        self.active_preset_idx = None;
        cx.notify();
    }

    /// Toggles enforcing priority balance across all 4 tiers.
    pub fn set_all_priorities(&mut self, enabled: bool, cx: &mut Context<Self>) {
        self.params.all_priorities = enabled;
        self.active_preset_idx = None;
        cx.notify();
    }

    /// Updates map station coloring mode.
    pub fn set_color_mode(&mut self, mode: MapColorMode, cx: &mut Context<Self>) {
        self.color_mode = mode;
        self.sync_map_canvas(cx);
        cx.notify();
    }

    /// Toggles district convex hulls on the map.
    pub fn set_show_hulls(&mut self, show: bool, cx: &mut Context<Self>) {
        self.show_hulls = show;
        self.sync_map_canvas(cx);
        cx.notify();
    }

    /// Toggles assignment spoke lines on the map.
    pub fn set_show_spokes(&mut self, show: bool, cx: &mut Context<Self>) {
        self.show_spokes = show;
        self.sync_map_canvas(cx);
        cx.notify();
    }

    /// Toggles CDMX neighborhood labels on the map.
    pub fn set_show_labels(&mut self, show: bool, cx: &mut Context<Self>) {
        self.show_labels = show;
        self.sync_map_canvas(cx);
        cx.notify();
    }

    /// Zooms the map canvas in around its center.
    pub fn zoom_in_map(&mut self, cx: &mut Context<Self>) {
        self.map_canvas.update(cx, |canvas, cx| {
            canvas.zoom_in(cx);
        });
    }

    /// Zooms the map canvas out around its center.
    pub fn zoom_out_map(&mut self, cx: &mut Context<Self>) {
        self.map_canvas.update(cx, |canvas, cx| {
            canvas.zoom_out(cx);
        });
    }

    /// Resets pan and zoom on the map canvas.
    pub fn reset_map_view(&mut self, cx: &mut Context<Self>) {
        self.map_canvas.update(cx, |canvas, cx| {
            canvas.reset_view(cx);
        });
    }

    /// Highlights a district on both the inspector and map canvas.
    pub fn select_district(&mut self, district: Option<usize>, cx: &mut Context<Self>) {
        self.selected_district = district;
        if district.is_some() {
            self.insights_open = true;
        }
        self.sync_map_canvas(cx);
        cx.notify();
    }

    /// Clears any active district or station spotlight selection.
    pub fn clear_selection(&mut self, cx: &mut Context<Self>) {
        self.selected_district = None;
        self.selected_station = None;
        self.sync_map_canvas(cx);
        cx.notify();
    }

    /// Dismisses an error status banner from the floating telemetry pill.
    pub fn dismiss_error(&mut self, cx: &mut Context<Self>) {
        if matches!(self.solver_status, SolverStatus::Error(_)) {
            self.solver_status = SolverStatus::Idle;
            cx.notify();
        }
    }

    /// Starts an off-thread optimization run guarded by monotonic `run_id`.
    pub fn start_optimization(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(instance) = self.loaded_instance.as_ref() else {
            self.solver_status = SolverStatus::Error("No instance loaded.".to_string());
            cx.notify();
            window.refresh();
            return;
        };

        self.latest_snapshot = None;
        self.selected_district = None;
        self.export_notice = None;
        self.insights_open = true;

        let (run_id, done_rx) = self
            .solver_controller
            .start_run(Arc::clone(&instance.parsed), self.params.clone());

        self.solver_status = SolverStatus::Running {
            run_id,
            iteration: 0,
            max_iterations: self.params.max_iterations.max(1),
        };
        self.sync_map_canvas(cx);

        self.active_run_task = Some(cx.spawn_in(window, async move |this, cx| {
            if let Ok(outcome) = done_rx.recv().await {
                _ = this.update_in(cx, |app, window, cx| {
                    app.handle_run_outcome(run_id, outcome, cx);
                    window.refresh();
                });
            }
        }));
        cx.notify();
        window.refresh();
    }

    /// Requests cooperative cancellation of the currently active optimization run.
    pub fn stop_optimization(&mut self, cx: &mut Context<Self>) {
        self.solver_controller.cancel_active();
        cx.notify();
    }

    /// Exports the current solution strictly to `<workspace_root>/districts_studio.geojson`.
    pub fn export_geojson(&mut self, cx: &mut Context<Self>) {
        let (Some(instance), Some(snapshot)) =
            (self.loaded_instance.as_ref(), self.latest_snapshot.as_ref())
        else {
            self.export_notice = Some(Err("No active solution to export.".to_string()));
            cx.notify();
            return;
        };

        let result = export_studio_geojson(
            &self.workspace_root,
            &instance.stations,
            &snapshot.solution,
            &instance.parsed.distances,
        )
        .map(|_| format!("Saved {STUDIO_GEOJSON_FILENAME}"));
        self.export_notice = Some(result);
        cx.notify();
    }

    /// Updates Benchmark Explorer instance filter.
    pub fn set_benchmark_instance_filter(
        &mut self,
        filter: BenchmarkInstanceFilter,
        cx: &mut Context<Self>,
    ) {
        self.benchmark_instance_filter = filter;
        cx.notify();
    }

    /// Updates Benchmark Explorer plotted metric.
    pub fn set_benchmark_metric(&mut self, metric: BenchmarkMetric, cx: &mut Context<Self>) {
        self.benchmark_metric = metric;
        cx.notify();
    }

    /// Toggles dark/light appearance across GPUI-Kit `Theme` and the map canvas.
    pub fn toggle_theme(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.is_dark = !self.is_dark;
        let mode = if self.is_dark {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        };
        Theme::change(mode, Some(window), cx);
        self.sync_map_canvas(cx);
        cx.notify();
    }

    fn reload_instance(&mut self, choice: InstanceChoice) {
        self.latest_snapshot = None;
        self.selected_district = None;
        self.selected_station = None;
        self.solver_status = SolverStatus::Idle;
        match LoadedInstance::load(&self.workspace_root, choice) {
            Ok(inst) => {
                self.loaded_instance = Some(inst);
                self.load_error = None;
            }
            Err(err) => {
                self.loaded_instance = None;
                self.load_error = Some(err);
                self.solver_status =
                    SolverStatus::Error(self.load_error.clone().unwrap_or_default());
            }
        }
    }

    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
    fn sync_sliders_to_params(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let k = self.params.num_clusters as f32;
        let alpha = self.params.balance_alpha as f32;
        let beta = self.params.priority_beta as f32;
        let iters = self.params.max_iterations as f32;

        self.slider_k.update(cx, |s, cx| s.set_value(k, window, cx));
        self.slider_alpha
            .update(cx, |s, cx| s.set_value(alpha, window, cx));
        self.slider_beta
            .update(cx, |s, cx| s.set_value(beta, window, cx));
        self.slider_iterations
            .update(cx, |s, cx| s.set_value(iters, window, cx));
    }

    fn sync_map_canvas(&mut self, cx: &mut Context<Self>) {
        let stations = self
            .loaded_instance
            .as_ref()
            .map_or_default(|inst| Arc::clone(&inst.stations));
        let solution = self
            .latest_snapshot
            .as_ref()
            .map(|snap| Arc::clone(&snap.solution));

        let data = MapRenderData {
            stations,
            solution,
            color_mode: self.color_mode,
            selected_district: self.selected_district,
            hovered_station: None,
            show_spokes: self.show_spokes,
            show_hulls: self.show_hulls,
            show_labels: self.show_labels,
            is_dark: self.is_dark,
        };
        self.map_canvas.update(cx, |canvas, cx| {
            canvas.set_data(data, cx);
        });
    }

    fn handle_snapshot(&mut self, snapshot: LiveRunSnapshot, cx: &mut Context<Self>) {
        if !self.solver_controller.accept_snapshot(&snapshot) {
            return;
        }
        if snapshot.is_final {
            self.solver_status = if snapshot.cancelled {
                SolverStatus::Cancelled {
                    elapsed_ms: snapshot.elapsed_ms,
                }
            } else {
                SolverStatus::Completed {
                    elapsed_ms: snapshot.elapsed_ms,
                    improvements: snapshot.num_improvements,
                }
            };
        } else {
            self.solver_status = SolverStatus::Running {
                run_id: snapshot.run_id,
                iteration: snapshot.iteration,
                max_iterations: snapshot.max_iterations,
            };
        }
        self.latest_snapshot = Some(snapshot);
        self.sync_map_canvas(cx);
        cx.notify();
    }

    fn handle_run_outcome(&mut self, run_id: u64, outcome: RunOutcome, cx: &mut Context<Self>) {
        if !self.solver_controller.accept_run_id(run_id) {
            return;
        }
        match outcome {
            RunOutcome::Finished(snapshot) => {
                self.handle_snapshot(snapshot, cx);
            }
            RunOutcome::CancelledBeforeStart { elapsed_ms } => {
                self.solver_status = SolverStatus::Cancelled { elapsed_ms };
                cx.notify();
            }
            RunOutcome::Failed(err) => {
                self.solver_status = SolverStatus::Error(err);
                cx.notify();
            }
        }
    }

    fn render_top_left_pill(
        &self,
        surface: &StudioSurface,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if self.active_tab == StudioTab::LiveStudio && self.zen_mode {
            return None;
        }

        let is_map = self.active_tab == StudioTab::LiveStudio;

        Some(
            h_flex()
                .id("floating-top-left-pill")
                .occlude()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .absolute()
                .top(px(14.0))
                .left(px(16.0))
                .items_center()
                .gap_3()
                .px_3()
                .py_1p5()
                .rounded_xl()
                .bg(surface.panel_bg)
                .border_1()
                .border_color(surface.panel_border)
                .shadow_lg()
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(div().size(px(8.0)).rounded_full().bg(surface.accent))
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::BOLD)
                                .text_color(surface.text_primary)
                                .child("BSS Studio"),
                        ),
                )
                .child(div().w(px(1.0)).h(px(16.0)).bg(surface.divider))
                .child(
                    h_flex()
                        .gap_1()
                        .items_center()
                        .child(nav_segment_chip(
                            "nav-tab-map",
                            "Map",
                            is_map,
                            surface,
                            cx.listener(|this, _event, _window, cx| {
                                this.set_active_tab(StudioTab::LiveStudio, cx);
                            }),
                        ))
                        .child(nav_segment_chip(
                            "nav-tab-benchmarks",
                            "Benchmarks",
                            !is_map,
                            surface,
                            cx.listener(|this, _event, _window, cx| {
                                this.set_active_tab(StudioTab::BenchmarkExplorer, cx);
                            }),
                        )),
                )
                .into_any_element(),
        )
    }

    #[allow(clippy::cast_precision_loss)]
    fn render_top_center_telemetry_pill(
        &self,
        surface: &StudioSurface,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if self.active_tab != StudioTab::LiveStudio {
            return None;
        }

        let danger_hover = surface.danger.alpha(0.20);
        let inner = match (&self.solver_status, self.latest_snapshot.as_ref()) {
            (SolverStatus::Error(err), _) => h_flex()
                .id("floating-telemetry-pill")
                .occlude()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .items_center()
                .gap_2p5()
                .px_3p5()
                .py_1p5()
                .rounded_full()
                .bg(surface.danger_soft)
                .border_1()
                .border_color(surface.danger.alpha(0.45))
                .shadow_lg()
                .child(div().size(px(7.0)).rounded_full().bg(surface.danger))
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(surface.danger)
                        .child(truncate_label(err, 48)),
                )
                .child(
                    div()
                        .id("dismiss-error-btn")
                        .px_1()
                        .rounded_md()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(surface.danger)
                        .cursor_pointer()
                        .hover(move |s| s.bg(danger_hover))
                        .on_click(cx.listener(|this, _event, _window, cx| {
                            this.dismiss_error(cx);
                        }))
                        .child("×"),
                )
                .into_any_element(),
            (_, Some(snap)) => render_snapshot_telemetry_pill(&self.solver_status, snap, surface),
            (
                SolverStatus::Running {
                    iteration,
                    max_iterations,
                    ..
                },
                None,
            ) => h_flex()
                .id("floating-telemetry-pill")
                .occlude()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .items_center()
                .gap_2p5()
                .px_4()
                .py_1p5()
                .rounded_full()
                .bg(surface.panel_bg)
                .border_1()
                .border_color(surface.panel_border)
                .shadow_lg()
                .child(div().size(px(7.0)).rounded_full().bg(surface.accent))
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(surface.text_primary)
                        .child("Finding feasible hubs…"),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(surface.text_muted)
                        .child(format!("{iteration} / {max_iterations}")),
                )
                .into_any_element(),
            _ => return None,
        };

        // Non-interactive centered wrapper passes mouse events through everywhere outside the pill.
        Some(
            div()
                .absolute()
                .top(px(14.0))
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .child(inner)
                .into_any_element(),
        )
    }

    fn render_top_right_pill(
        &self,
        surface: &StudioSurface,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let station_count_text = self.loaded_instance.as_ref().map_or_else(
            || "No dataset".to_string(),
            |inst| format!("{} stations", inst.stations.len()),
        );
        let is_live = self.active_tab == StudioTab::LiveStudio;
        let show_station_meta = !is_live || !self.zen_mode;
        let panel_hover = surface.panel_hover;
        let text_primary = surface.text_primary;

        let mut pill = h_flex()
            .id("floating-top-right-pill")
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .absolute()
            .top(px(14.0))
            .right(px(16.0))
            .items_center()
            .gap_2()
            .px_2p5()
            .py_1p5()
            .rounded_xl()
            .bg(surface.panel_bg)
            .border_1()
            .border_color(surface.panel_border)
            .shadow_lg();

        if show_station_meta {
            pill = pill
                .child(
                    div()
                        .px_1()
                        .text_xs()
                        .text_color(surface.text_muted)
                        .child(station_count_text),
                )
                .child(div().w(px(1.0)).h(px(14.0)).bg(surface.divider));
        }

        if is_live {
            let zen_label = if self.zen_mode { "Show HUD" } else { "Zen" };
            let mut zen_btn = div()
                .id("zen-toggle-btn")
                .px_2()
                .py_1()
                .rounded_lg()
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .cursor_pointer()
                .on_click(cx.listener(|this, _event, _window, cx| {
                    this.toggle_zen_mode(cx);
                }));

            if self.zen_mode {
                zen_btn = zen_btn
                    .bg(surface.accent_soft)
                    .text_color(surface.accent)
                    .font_weight(FontWeight::SEMIBOLD);
            } else {
                zen_btn = zen_btn
                    .text_color(surface.text_secondary)
                    .hover(move |s| s.bg(panel_hover).text_color(text_primary));
            }

            pill = pill
                .child(zen_btn.child(zen_label))
                .child(div().w(px(1.0)).h(px(14.0)).bg(surface.divider));
        }

        pill.child(
            div()
                .id("theme-toggle-btn")
                .px_2()
                .py_1()
                .rounded_lg()
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(surface.text_secondary)
                .cursor_pointer()
                .hover(move |s| s.bg(panel_hover).text_color(text_primary))
                .on_click(cx.listener(|this, _event, window, cx| {
                    this.toggle_theme(window, cx);
                }))
                .child(if self.is_dark { "Light" } else { "Dark" }),
        )
    }

    fn render_bottom_left_zoom_pill(
        surface: &StudioSurface,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        h_flex()
            .id("floating-zoom-pill")
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .absolute()
            .bottom(px(16.0))
            .left(px(16.0))
            .h(px(34.0))
            .px_1()
            .gap_0p5()
            .items_center()
            .rounded_xl()
            .bg(surface.panel_bg)
            .border_1()
            .border_color(surface.panel_border)
            .shadow_lg()
            .child(viewport_pill_btn(
                "map-zoom-in-btn",
                "+",
                surface,
                cx.listener(|this, _event, _window, cx| {
                    this.zoom_in_map(cx);
                }),
            ))
            .child(div().w(px(1.0)).h(px(16.0)).bg(surface.divider))
            .child(viewport_pill_btn(
                "map-zoom-out-btn",
                "−",
                surface,
                cx.listener(|this, _event, _window, cx| {
                    this.zoom_out_map(cx);
                }),
            ))
            .child(div().w(px(1.0)).h(px(16.0)).bg(surface.divider))
            .child(viewport_pill_btn(
                "map-fit-btn",
                "Fit",
                surface,
                cx.listener(|this, _event, _window, cx| {
                    this.reset_map_view(cx);
                }),
            ))
    }

    fn render_bottom_center_lens_dock(
        &self,
        surface: &StudioSurface,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let modes = [
            (MapColorMode::District, "Districts"),
            (MapColorMode::Priority, "Priority"),
            (MapColorMode::NetFlow, "Net Flow"),
        ];

        let mut dock = h_flex()
            .id("floating-lens-dock")
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .items_center()
            .gap_1p5()
            .px_2p5()
            .py_1()
            .rounded_full()
            .bg(surface.panel_bg)
            .border_1()
            .border_color(surface.panel_border)
            .shadow_lg();

        for (idx, (mode, label)) in modes.into_iter().enumerate() {
            dock = dock.child(lens_mode_chip(
                ("lens-mode-chip", idx),
                label,
                self.color_mode == mode,
                surface,
                cx.listener(move |this, _event, _window, cx| {
                    this.set_color_mode(mode, cx);
                }),
            ));
        }

        dock = dock
            .child(div().w(px(1.0)).h(px(16.0)).bg(surface.divider))
            .child(layer_toggle_chip(
                "layer-hulls-chip",
                "Hulls",
                self.show_hulls,
                surface,
                cx.listener(|this, _event, _window, cx| {
                    this.set_show_hulls(!this.show_hulls, cx);
                }),
            ))
            .child(layer_toggle_chip(
                "layer-spokes-chip",
                "Spokes",
                self.show_spokes,
                surface,
                cx.listener(|this, _event, _window, cx| {
                    this.set_show_spokes(!this.show_spokes, cx);
                }),
            ))
            .child(layer_toggle_chip(
                "layer-labels-chip",
                "Labels",
                self.show_labels,
                surface,
                cx.listener(|this, _event, _window, cx| {
                    this.set_show_labels(!this.show_labels, cx);
                }),
            ));

        if self.latest_snapshot.is_some() {
            dock = append_export_controls(dock, self.export_notice.as_ref(), surface, cx);
        }

        // Non-interactive centered wrapper passes mouse events through everywhere outside the dock.
        div()
            .absolute()
            .bottom(px(16.0))
            .left_0()
            .right_0()
            .flex()
            .justify_center()
            .child(dock)
    }

    fn render_live_studio(
        &mut self,
        surface: &StudioSurface,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        if let Some(err) = self.load_error.as_ref() {
            return v_flex()
                .size_full()
                .items_center()
                .justify_center()
                .p_6()
                .bg(surface.canvas_bg)
                .child(
                    v_flex()
                        .max_w(px(520.0))
                        .p_4()
                        .rounded_xl()
                        .bg(surface.danger_soft)
                        .border_1()
                        .border_color(surface.danger.alpha(0.5))
                        .gap_1()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::BOLD)
                                .text_color(surface.danger)
                                .child("Instance Load Error"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(surface.text_primary)
                                .child(err.clone()),
                        ),
                )
                .into_any_element();
        }

        let mut root = div()
            .relative()
            .size_full()
            .overflow_hidden()
            .child(self.map_canvas.clone());

        if !self.zen_mode {
            root = root
                .child(render_floating_controls(self, window, cx))
                .children(render_floating_insights(self, window, cx))
                .child(Self::render_bottom_left_zoom_pill(surface, cx))
                .child(self.render_bottom_center_lens_dock(surface, cx));
        }

        root.into_any_element()
    }
}

impl Render for StudioApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let surface = StudioSurface::for_dark(self.is_dark);

        let body = match self.active_tab {
            StudioTab::LiveStudio => self
                .render_live_studio(&surface, window, cx)
                .into_any_element(),
            StudioTab::BenchmarkExplorer => div()
                .size_full()
                .child(render_benchmark_explorer(self, window, cx))
                .into_any_element(),
        };

        div()
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(surface.canvas_bg)
            .text_color(surface.text_primary)
            .child(body)
            .children(self.render_top_left_pill(&surface, cx))
            .children(self.render_top_center_telemetry_pill(&surface, cx))
            .child(self.render_top_right_pill(&surface, cx))
    }
}

fn append_export_controls(
    mut dock: gpui_kit::Stateful<gpui_kit::Div>,
    export_notice: Option<&Result<String, String>>,
    surface: &StudioSurface,
    cx: &mut Context<StudioApp>,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let panel_hover = surface.panel_hover;
    dock = dock
        .child(div().w(px(1.0)).h(px(16.0)).bg(surface.divider))
        .child(
            div()
                .id("export-geojson-btn")
                .px_2p5()
                .py_1()
                .rounded_full()
                .bg(surface.panel_subtle)
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(surface.text_primary)
                .cursor_pointer()
                .hover(move |s| s.bg(panel_hover))
                .on_click(cx.listener(|this, _event, _window, cx| {
                    this.export_geojson(cx);
                }))
                .child("Export GeoJSON"),
        );

    if let Some(notice) = export_notice {
        let badge = match notice {
            Ok(msg) => div()
                .px_2()
                .py_0p5()
                .rounded_full()
                .bg(surface.accent_soft)
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(surface.accent)
                .child(msg.clone()),
            Err(err) => div()
                .px_2()
                .py_0p5()
                .rounded_full()
                .bg(surface.danger_soft)
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(surface.danger)
                .child(truncate_label(err, 28)),
        };
        dock = dock.child(badge);
    }

    dock
}

#[allow(clippy::cast_precision_loss)]
fn render_snapshot_telemetry_pill(
    status: &SolverStatus,
    snap: &LiveRunSnapshot,
    surface: &StudioSurface,
) -> AnyElement {
    let dist_text = format!("{} m", format_thousands(snap.best_objective.0));
    let saved = snap
        .initial_objective
        .0
        .saturating_sub(snap.best_objective.0);
    let pct = if snap.initial_objective.0 > 0 {
        (f64::from(saved) / f64::from(snap.initial_objective.0)) * 100.0
    } else {
        0.0
    };
    let sign = if saved > 0 { "-" } else { "" };

    let (status_color, status_text) = match status {
        SolverStatus::Running {
            iteration,
            max_iterations,
            ..
        } => (
            surface.warning,
            format!("Solving {iteration}/{max_iterations}"),
        ),
        SolverStatus::Cancelled { .. } => (surface.warning, "Stopped".to_string()),
        _ if snap.is_final && !snap.violations.is_empty() => {
            let count = snap.violations.len();
            let noun = if count == 1 {
                "Violation"
            } else {
                "Violations"
            };
            (surface.danger, format!("{count} {noun}"))
        }
        _ => (surface.accent, "Feasible".to_string()),
    };

    let zones = snap.solution.districts.len();
    let secs = snap.elapsed_ms as f64 / 1000.0;

    let mut pill = h_flex()
        .id("floating-telemetry-pill")
        .occlude()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .items_center()
        .gap_3()
        .px_4()
        .py_1p5()
        .rounded_full()
        .bg(surface.panel_bg)
        .border_1()
        .border_color(surface.panel_border)
        .shadow_lg()
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::BOLD)
                .text_color(surface.text_primary)
                .child(dist_text),
        );

    if snap.initial_objective.0 > 0 {
        pill = pill.child(
            div()
                .px_2()
                .py_0p5()
                .rounded_full()
                .bg(surface.accent_soft)
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(surface.accent)
                .child(format!("{sign}{pct:.1}%")),
        );
    }

    pill.child(div().w(px(1.0)).h(px(14.0)).bg(surface.divider))
        .child(
            h_flex()
                .gap_1p5()
                .items_center()
                .child(div().size(px(7.0)).rounded_full().bg(status_color))
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(surface.text_primary)
                        .child(status_text),
                ),
        )
        .child(div().w(px(1.0)).h(px(14.0)).bg(surface.divider))
        .child(
            div()
                .text_xs()
                .text_color(surface.text_secondary)
                .child(format!("{zones} zones · {secs:.1}s")),
        )
        .into_any_element()
}

fn nav_segment_chip(
    id: &'static str,
    label: &'static str,
    active: bool,
    surface: &StudioSurface,
    on_click: impl Fn(&gpui_kit::ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
) -> impl IntoElement {
    let panel_hover = surface.panel_hover;
    let text_secondary = surface.text_secondary;
    let mut chip = div()
        .id(id)
        .px_2p5()
        .py_1()
        .rounded_lg()
        .text_xs()
        .cursor_pointer()
        .on_click(on_click);

    if active {
        chip = chip
            .bg(surface.panel_subtle)
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(surface.text_primary);
    } else {
        chip = chip
            .font_weight(FontWeight::MEDIUM)
            .text_color(surface.text_muted)
            .hover(move |s| s.bg(panel_hover).text_color(text_secondary));
    }

    chip.child(label)
}

fn viewport_pill_btn(
    id: &'static str,
    label: &'static str,
    surface: &StudioSurface,
    on_click: impl Fn(&gpui_kit::ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
) -> impl IntoElement {
    let panel_hover = surface.panel_hover;
    div()
        .id(id)
        .px_2()
        .py_1()
        .rounded_lg()
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(surface.text_primary)
        .cursor_pointer()
        .hover(move |s| s.bg(panel_hover))
        .on_click(on_click)
        .child(label)
}

fn lens_mode_chip(
    id: (&'static str, usize),
    label: &'static str,
    active: bool,
    surface: &StudioSurface,
    on_click: impl Fn(&gpui_kit::ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
) -> impl IntoElement {
    let panel_hover = surface.panel_hover;
    let text_primary = surface.text_primary;
    let mut chip = div()
        .id(id)
        .px_2p5()
        .py_1()
        .rounded_full()
        .text_xs()
        .cursor_pointer()
        .on_click(on_click);

    if active {
        chip = chip
            .bg(surface.accent_soft)
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(surface.accent);
    } else {
        chip = chip
            .font_weight(FontWeight::MEDIUM)
            .text_color(surface.text_secondary)
            .hover(move |s| s.bg(panel_hover).text_color(text_primary));
    }

    chip.child(label)
}

fn layer_toggle_chip(
    id: &'static str,
    label: &'static str,
    active: bool,
    surface: &StudioSurface,
    on_click: impl Fn(&gpui_kit::ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
) -> impl IntoElement {
    let panel_hover = surface.panel_hover;
    let text_secondary = surface.text_secondary;
    let mut chip = div()
        .id(id)
        .px_2()
        .py_1()
        .rounded_full()
        .text_xs()
        .cursor_pointer()
        .on_click(on_click);

    if active {
        chip = chip
            .bg(surface.panel_subtle)
            .font_weight(FontWeight::MEDIUM)
            .text_color(surface.text_primary);
    } else {
        chip = chip
            .font_weight(FontWeight::NORMAL)
            .text_color(surface.text_muted)
            .hover(move |s| s.bg(panel_hover).text_color(text_secondary));
    }

    chip.child(label)
}
