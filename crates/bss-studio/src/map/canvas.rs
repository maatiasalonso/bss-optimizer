use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use bss_domain::{DistrictingSolution, PriorityTier, Station};
use gpui_kit::component::v_flex;
use gpui_kit::{
    canvas, fill, point, px, quad, App, BorderStyle, Bounds, Context, EventEmitter, Font,
    FontWeight, Hsla, InteractiveElement, IntoElement, LineCap, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ParentElement, PathBuilder, PathStyle, Pixels, Point, Render,
    ScrollDelta, ScrollEvent, SharedString, StrokeOptions, Styled, TextAlign, TextRun, Window,
};

use crate::map::geometry::{
    compute_scale_bar, convex_hull, haversine_meters, nearest_station, visible_neighborhoods,
    GeoBounds, GeoProjection, MapViewport,
};
use crate::theme::{district_color, net_flow_color, priority_color, MapColorMode, MapPalette};

const BOUNDS_PADDING_RATIO: f64 = 0.08;
const HOVER_HIT_RADIUS_PX: f32 = 12.0;
const DRAG_THRESHOLD_PX: f32 = 3.0;
const SCROLL_LINES_TO_PX: f32 = 24.0;
const MAX_SCALE_BAR_PX: f32 = 110.0;
const ZOOM_BUTTON_STEP: f32 = 1.35;
const FALLBACK_CANVAS_WIDTH_PX: f32 = 800.0;
const FALLBACK_CANVAS_HEIGHT_PX: f32 = 600.0;
const LABEL_COLLISION_PADDING_PX: f32 = 10.0;
const GRID_STEP_COARSE_DEG: f64 = 0.02;
const GRID_STEP_MEDIUM_DEG: f64 = 0.01;
const GRID_STEP_FINE_DEG: f64 = 0.005;

/// Axis-aligned screen-space bounding box for collision-filtered map labels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScreenLabelRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// Filters candidate screen-space label rectangles in priority order, dropping
/// any candidate whose `padding_px`-expanded box overlaps an already-accepted
/// label. Returns the indices of accepted labels in original order.
#[must_use]
pub fn filter_non_overlapping_labels(
    candidates: &[ScreenLabelRect],
    padding_px: f32,
) -> Vec<usize> {
    let pad = padding_px.max(0.0);
    let mut accepted_indices = Vec::with_capacity(candidates.len());
    let mut accepted_boxes: Vec<ScreenLabelRect> = Vec::with_capacity(candidates.len());

    for (idx, candidate) in candidates.iter().enumerate() {
        let overlaps = accepted_boxes.iter().any(|existing| {
            candidate.x < existing.x + existing.width + pad
                && existing.x < candidate.x + candidate.width + pad
                && candidate.y < existing.y + existing.height + pad
                && existing.y < candidate.y + candidate.height + pad
        });
        if !overlaps {
            accepted_boxes.push(*candidate);
            accepted_indices.push(idx);
        }
    }

    accepted_indices
}

/// Immutable snapshot of map inputs rendered by [`MapCanvasView`].
#[derive(Debug, Clone, Default)]
// Reason: `MapRenderData` carries independent UI layer/theme visibility toggles.
#[allow(clippy::struct_excessive_bools)]
pub struct MapRenderData {
    pub stations: Arc<Vec<Station>>,
    pub solution: Option<Arc<DistrictingSolution>>,
    pub color_mode: MapColorMode,
    pub selected_district: Option<usize>,
    pub hovered_station: Option<usize>,
    pub show_spokes: bool,
    pub show_hulls: bool,
    pub show_labels: bool,
    pub is_dark: bool,
}

/// Events emitted by [`MapCanvasView`] when the user selects a station or district.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapCanvasEvent {
    DistrictSelected(Option<usize>),
    StationSelected(Option<usize>),
}

#[derive(Debug, Clone, Copy)]
struct DragPanState {
    last_window_pos: Point<Pixels>,
    start_window_pos: Point<Pixels>,
    did_drag: bool,
}

#[derive(Debug)]
struct PaintPrepared {
    data: MapRenderData,
    screen_points: Vec<(f32, f32)>,
    station_to_district: Vec<Option<usize>>,
    max_abs_flow: i32,
    max_activity: i32,
}

/// Interactive GPU-accelerated map canvas displaying ECOBICI stations, district
/// hulls, assignment spokes, hubs, scale bar, and hover inspection tooltips.
#[derive(Debug)]
pub struct MapCanvasView {
    data: MapRenderData,
    projection: Option<GeoProjection>,
    viewport: MapViewport,
    drag_state: Option<DragPanState>,
    last_canvas_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
}

impl EventEmitter<MapCanvasEvent> for MapCanvasView {}

impl MapCanvasView {
    /// Creates a new [`MapCanvasView`] initialized from `data`.
    #[must_use]
    pub fn new(data: MapRenderData) -> Self {
        let projection = GeoBounds::from_stations(&data.stations, BOUNDS_PADDING_RATIO)
            .map(GeoProjection::from_bounds);
        Self {
            data,
            projection,
            viewport: MapViewport::default(),
            drag_state: None,
            last_canvas_bounds: Rc::new(Cell::new(None)),
        }
    }

    /// Replaces the current render snapshot. Recomputes the geographic projection
    /// and resets the viewport if the underlying station slice changed.
    pub fn set_data(&mut self, data: MapRenderData, cx: &mut Context<Self>) {
        let stations_changed = !Arc::ptr_eq(&self.data.stations, &data.stations);
        self.data = data;
        if stations_changed || self.projection.is_none() {
            self.projection = GeoBounds::from_stations(&self.data.stations, BOUNDS_PADDING_RATIO)
                .map(GeoProjection::from_bounds);
            if stations_changed {
                self.viewport.fit_to_bounds();
            }
        }
        cx.notify();
    }

    /// Returns a reference to the current [`MapRenderData`].
    #[must_use]
    pub fn data(&self) -> &MapRenderData {
        &self.data
    }

    /// Returns the active [`MapViewport`].
    #[must_use]
    pub fn viewport(&self) -> MapViewport {
        self.viewport
    }

    /// Resets pan and zoom to fit the dataset bounds and triggers a re-render.
    pub fn reset_view(&mut self, cx: &mut Context<Self>) {
        self.viewport.fit_to_bounds();
        cx.notify();
    }

    /// Zooms in centered on the active canvas viewport.
    pub fn zoom_in(&mut self, cx: &mut Context<Self>) {
        self.zoom_centered(ZOOM_BUTTON_STEP, cx);
    }

    /// Zooms out centered on the active canvas viewport.
    pub fn zoom_out(&mut self, cx: &mut Context<Self>) {
        self.zoom_centered(1.0 / ZOOM_BUTTON_STEP, cx);
    }

    /// Returns the current zoom multiplier.
    #[must_use]
    pub fn zoom_level(&self) -> f32 {
        self.viewport.zoom
    }

    fn zoom_centered(&mut self, factor: f32, cx: &mut Context<Self>) {
        let (width, height) = self.last_canvas_bounds.get().map_or(
            (FALLBACK_CANVAS_WIDTH_PX, FALLBACK_CANVAS_HEIGHT_PX),
            |bounds| {
                (
                    f32::from(bounds.size.width).max(1.0),
                    f32::from(bounds.size.height).max(1.0),
                )
            },
        );
        self.viewport
            .zoom_at_cursor(factor, width * 0.5, height * 0.5, width, height);
        cx.notify();
    }

    fn local_coords(&self, window_pos: Point<Pixels>) -> Option<(f32, f32, f32, f32)> {
        let bounds = self.last_canvas_bounds.get()?;
        let width = f32::from(bounds.size.width);
        let height = f32::from(bounds.size.height);
        if width <= 0.0 || height <= 0.0 {
            return None;
        }
        let local_x = f32::from(window_pos.x - bounds.origin.x);
        let local_y = f32::from(window_pos.y - bounds.origin.y);
        Some((local_x, local_y, width, height))
    }

    fn handle_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if event.click_count >= 2 {
            self.drag_state = None;
            self.reset_view(cx);
            return;
        }

        self.drag_state = Some(DragPanState {
            last_window_pos: event.position,
            start_window_pos: event.position,
            did_drag: false,
        });
    }

    fn handle_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if event.dragging() {
            if let Some(mut drag) = self.drag_state {
                let dx = f32::from(event.position.x - drag.last_window_pos.x);
                let dy = f32::from(event.position.y - drag.last_window_pos.y);
                let span_x = f32::from(event.position.x - drag.start_window_pos.x);
                let span_y = f32::from(event.position.y - drag.start_window_pos.y);

                if span_x * span_x + span_y * span_y > DRAG_THRESHOLD_PX * DRAG_THRESHOLD_PX {
                    drag.did_drag = true;
                }
                self.viewport.pan_by(dx, dy);
                drag.last_window_pos = event.position;
                self.drag_state = Some(drag);
                cx.notify();
                return;
            }
        }

        let next_hover = self.hit_test_window_pos(event.position);
        if next_hover != self.data.hovered_station {
            self.data.hovered_station = next_hover;
            cx.notify();
        }
    }

    fn handle_mouse_up(
        &mut self,
        event: &MouseUpEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let drag = self.drag_state.take();
        if drag.is_some_and(|state| state.did_drag) || event.click_count >= 2 {
            return;
        }

        let hit_station = self.hit_test_window_pos(event.position);
        cx.emit(MapCanvasEvent::StationSelected(hit_station));

        let next_district = match (hit_station, self.data.solution.as_ref()) {
            (Some(st_idx), Some(solution)) => find_district_for_station(solution, st_idx),
            _ => None,
        };

        if next_district != self.data.selected_district {
            self.data.selected_district = next_district;
            cx.emit(MapCanvasEvent::DistrictSelected(next_district));
            cx.notify();
        }
    }

    fn handle_scroll(&mut self, event: &ScrollEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let Some((local_x, local_y, width, height)) = self.local_coords(event.position) else {
            return;
        };

        let delta_y = match event.delta {
            ScrollDelta::Pixels(pixels) => f32::from(pixels.y),
            ScrollDelta::Lines(lines) => lines.y * SCROLL_LINES_TO_PX,
        };

        if delta_y.abs() <= f32::EPSILON {
            return;
        }

        let zoom_factor = (delta_y * 0.004).exp().clamp(0.75, 1.35);
        self.viewport
            .zoom_at_cursor(zoom_factor, local_x, local_y, width, height);
        cx.notify();
    }

    fn hit_test_window_pos(&self, window_pos: Point<Pixels>) -> Option<usize> {
        let projection = self.projection.as_ref()?;
        let (local_x, local_y, width, height) = self.local_coords(window_pos)?;
        nearest_station(
            &self.data.stations,
            projection,
            &self.viewport,
            (width, height),
            local_x,
            local_y,
            HOVER_HIT_RADIUS_PX,
        )
    }
}

impl Render for MapCanvasView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let data = self.data.clone();
        let projection = self.projection;
        let viewport = self.viewport;
        let bounds_cell = Rc::clone(&self.last_canvas_bounds);

        v_flex()
            .size_full()
            .min_w_0()
            .min_h_0()
            .relative()
            .on_mouse_down(MouseButton::Left, cx.listener(Self::handle_mouse_down))
            .on_mouse_move(cx.listener(Self::handle_mouse_move))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::handle_mouse_up))
            .on_scroll(cx.listener(Self::handle_scroll))
            .child(
                canvas(
                    move |bounds, _window, _cx| {
                        bounds_cell.set(Some(bounds));
                        prepare_paint_state(data, projection.as_ref(), &viewport, bounds)
                    },
                    move |bounds, prepared, window, cx| {
                        paint_map_scene(
                            bounds,
                            projection.as_ref(),
                            &viewport,
                            &prepared,
                            window,
                            cx,
                        );
                    },
                )
                .flex_1()
                .size_full(),
            )
    }
}

fn find_district_for_station(solution: &DistrictingSolution, station_idx: usize) -> Option<usize> {
    let assigned_hub = *solution.assignments.get(station_idx)?;
    solution
        .districts
        .iter()
        .position(|district| district.hub_station == assigned_hub)
}

fn prepare_paint_state(
    data: MapRenderData,
    projection: Option<&GeoProjection>,
    viewport: &MapViewport,
    bounds: Bounds<Pixels>,
) -> PaintPrepared {
    let origin_x = f32::from(bounds.origin.x);
    let origin_y = f32::from(bounds.origin.y);
    let width = f32::from(bounds.size.width);
    let height = f32::from(bounds.size.height);

    let mut screen_points = Vec::with_capacity(data.stations.len());
    let mut max_abs_flow = 0i32;
    let mut max_activity = 1i32;

    for station in data.stations.iter() {
        let abs_flow = station.net_flow().0.saturating_abs();
        if abs_flow > max_abs_flow {
            max_abs_flow = abs_flow;
        }
        let activity = station.total_activity();
        if activity > max_activity {
            max_activity = activity;
        }

        if let Some(proj) = projection {
            let (wx, wy) = proj.project(station.lat, station.lon);
            let (sx, sy) = viewport.world_to_screen(wx, wy, width, height);
            screen_points.push((origin_x + sx, origin_y + sy));
        }
    }

    let mut station_to_district = vec![None; data.stations.len()];
    if let Some(solution) = data.solution.as_ref() {
        for (d_idx, district) in solution.districts.iter().enumerate() {
            for &member in &district.member_stations {
                if let Some(slot) = station_to_district.get_mut(member.0) {
                    *slot = Some(d_idx);
                }
            }
        }
    }

    PaintPrepared {
        data,
        screen_points,
        station_to_district,
        max_abs_flow,
        max_activity,
    }
}

fn paint_map_scene(
    bounds: Bounds<Pixels>,
    projection: Option<&GeoProjection>,
    viewport: &MapViewport,
    prepared: &PaintPrepared,
    window: &mut Window,
    cx: &mut App,
) {
    let palette = MapPalette::for_dark(prepared.data.is_dark);

    paint_background_and_grid(bounds, projection, viewport, &palette, window);

    let Some(proj) = projection else {
        return;
    };

    if let Some(solution) = prepared.data.solution.as_ref() {
        if prepared.data.show_hulls {
            paint_district_hulls(
                &prepared.data,
                solution,
                &prepared.screen_points,
                &palette,
                window,
            );
        }
        if prepared.data.show_spokes {
            paint_spokes(
                &prepared.data,
                solution,
                &prepared.screen_points,
                &palette,
                window,
            );
        }
    }

    paint_stations(bounds, viewport, prepared, &palette, window);

    if let Some(solution) = prepared.data.solution.as_ref() {
        paint_hub_markers(
            &prepared.data,
            solution,
            &prepared.screen_points,
            &palette,
            window,
        );
    }

    if prepared.data.show_labels {
        paint_neighborhood_labels(bounds, proj, viewport, &palette, window, cx);
    }

    paint_scale_bar_overlay(bounds, proj, viewport, &palette, window, cx);
    paint_hover_tooltip(bounds, prepared, &palette, window, cx);
}

#[allow(clippy::cast_possible_truncation)]
fn paint_background_and_grid(
    bounds: Bounds<Pixels>,
    projection: Option<&GeoProjection>,
    viewport: &MapViewport,
    palette: &MapPalette,
    window: &mut Window,
) {
    window.paint_quad(fill(bounds, palette.canvas_bg));

    let Some(proj) = projection else {
        return;
    };

    let width = f32::from(bounds.size.width);
    let height = f32::from(bounds.size.height);
    if width <= 1.0 || height <= 1.0 {
        return;
    }

    let origin_x = f32::from(bounds.origin.x);
    let origin_y = f32::from(bounds.origin.y);

    let top_left = viewport.screen_to_world(0.0, 0.0, width, height);
    let bottom_right = viewport.screen_to_world(width, height, width, height);
    let (max_lat, min_lon) = proj.unproject(top_left.0, top_left.1);
    let (min_lat, max_lon) = proj.unproject(bottom_right.0, bottom_right.1);

    let step = if viewport.zoom >= 4.0 {
        GRID_STEP_FINE_DEG
    } else if viewport.zoom >= 2.0 {
        GRID_STEP_MEDIUM_DEG
    } else {
        GRID_STEP_COARSE_DEG
    };

    let mut builder = PathBuilder::stroke(px(1.0));

    let start_lat = (min_lat / step).floor() as i32;
    let end_lat = (max_lat / step).ceil() as i32;
    for lat_tick in start_lat..=end_lat {
        let lat = f64::from(lat_tick) * step;
        let (_, wy) = proj.project(lat, min_lon);
        let (_, sy) = viewport.world_to_screen(0.5, wy, width, height);
        if sy >= -2.0 && sy <= height + 2.0 {
            builder.move_to(point(px(origin_x), px(origin_y + sy)));
            builder.line_to(point(px(origin_x + width), px(origin_y + sy)));
        }
    }

    let start_lon = (min_lon / step).floor() as i32;
    let end_lon = (max_lon / step).ceil() as i32;
    for lon_tick in start_lon..=end_lon {
        let lon = f64::from(lon_tick) * step;
        let (wx, _) = proj.project(min_lat, lon);
        let (sx, _) = viewport.world_to_screen(wx, 0.5, width, height);
        if sx >= -2.0 && sx <= width + 2.0 {
            builder.move_to(point(px(origin_x + sx), px(origin_y)));
            builder.line_to(point(px(origin_x + sx), px(origin_y + height)));
        }
    }

    if let Ok(path) = builder.build() {
        window.paint_path(path, palette.grid_line);
    }
}

fn paint_neighborhood_labels(
    bounds: Bounds<Pixels>,
    projection: &GeoProjection,
    viewport: &MapViewport,
    palette: &MapPalette,
    window: &mut Window,
    cx: &mut App,
) {
    let origin_x = f32::from(bounds.origin.x);
    let origin_y = f32::from(bounds.origin.y);
    let width = f32::from(bounds.size.width);
    let height = f32::from(bounds.size.height);

    let font = Font {
        weight: FontWeight::SEMIBOLD,
        ..Font::default()
    };
    let font_size = px(10.0);
    let line_height = px(13.0);
    let pill_pad_x = 7.0;
    let pill_pad_y = 2.5;
    let pill_h = 13.0 + pill_pad_y * 2.0;

    let mut candidate_rects = Vec::new();
    let mut candidate_shaped = Vec::new();

    for label in visible_neighborhoods(&projection.bounds()) {
        let (wx, wy) = projection.project(label.lat, label.lon);
        let (sx, sy) = viewport.world_to_screen(wx, wy, width, height);

        let text: SharedString = label.name.to_uppercase().into();
        let run = TextRun {
            len: text.len(),
            font: font.clone(),
            color: palette.neighborhood_label,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let shaped = window
            .text_system()
            .shape_line(text, font_size, &[run], None);
        let pill_w = f32::from(shaped.width()) + pill_pad_x * 2.0;
        let pill_x = origin_x + sx - pill_w * 0.5;
        let pill_y = origin_y + sy - pill_h * 0.5;

        if pill_x < origin_x + 12.0
            || pill_x + pill_w > origin_x + width - 12.0
            || pill_y < origin_y + 12.0
            || pill_y + pill_h > origin_y + height - 12.0
        {
            continue;
        }

        candidate_rects.push(ScreenLabelRect {
            x: pill_x,
            y: pill_y,
            width: pill_w,
            height: pill_h,
        });
        candidate_shaped.push(shaped);
    }

    for idx in filter_non_overlapping_labels(&candidate_rects, LABEL_COLLISION_PADDING_PX) {
        let rect = candidate_rects[idx];
        let shaped = &candidate_shaped[idx];

        window.paint_quad(quad(
            Bounds::from_corners(
                point(px(rect.x), px(rect.y)),
                point(px(rect.x + rect.width), px(rect.y + rect.height)),
            ),
            px(rect.height * 0.5),
            palette.label_pill_bg,
            px(1.0),
            palette.label_pill_border,
            BorderStyle::Solid,
        ));

        let _ = shaped.paint(
            point(px(rect.x + pill_pad_x), px(rect.y + pill_pad_y)),
            line_height,
            TextAlign::Left,
            None,
            window,
            cx,
        );
    }
}

fn paint_district_hulls(
    data: &MapRenderData,
    solution: &DistrictingSolution,
    screen_points: &[(f32, f32)],
    palette: &MapPalette,
    window: &mut Window,
) {
    let mut member_pts = Vec::new();
    for (d_idx, district) in solution.districts.iter().enumerate() {
        member_pts.clear();
        for &member in &district.member_stations {
            if let Some(&pt) = screen_points.get(member.0) {
                member_pts.push(pt);
            }
        }

        let hull = convex_hull(&member_pts);
        if hull.is_empty() {
            continue;
        }

        let (fill_alpha, border_alpha, border_width) = match data.selected_district {
            Some(sel) if sel == d_idx => (
                palette.selected_hull_fill_alpha,
                palette.selected_hull_border_alpha,
                2.4,
            ),
            Some(_) => (
                palette.dimmed_hull_alpha,
                palette.hull_border_alpha * 0.35,
                1.0,
            ),
            None => (palette.hull_fill_alpha, palette.hull_border_alpha, 1.4),
        };

        let base = district_color(d_idx);
        let fill_color = base.alpha(fill_alpha);
        let border_color = base.alpha(border_alpha);

        match hull.as_slice() {
            [(hx, hy)] => {
                let radius = 15.0;
                let rect = Bounds::from_corners(
                    point(px(hx - radius), px(hy - radius)),
                    point(px(hx + radius), px(hy + radius)),
                );
                window.paint_quad(quad(
                    rect,
                    px(radius),
                    fill_color,
                    px(border_width),
                    border_color,
                    BorderStyle::Solid,
                ));
            }
            [(x0, y0), (x1, y1)] => {
                let mut capsule =
                    PathBuilder::default().with_style(PathStyle::Stroke(StrokeOptions {
                        line_width: 14.0,
                        line_cap: LineCap::Round,
                        ..StrokeOptions::default()
                    }));
                capsule.move_to(point(px(*x0), px(*y0)));
                capsule.line_to(point(px(*x1), px(*y1)));
                if let Ok(path) = capsule.build() {
                    window.paint_path(path, fill_color);
                }

                let mut outline = PathBuilder::stroke(px(border_width));
                outline.move_to(point(px(*x0), px(*y0)));
                outline.line_to(point(px(*x1), px(*y1)));
                if let Ok(path) = outline.build() {
                    window.paint_path(path, border_color);
                }
            }
            vertices => {
                let mut fill_builder = PathBuilder::fill();
                let mut stroke_builder = PathBuilder::stroke(px(border_width));

                let first = point(px(vertices[0].0), px(vertices[0].1));
                fill_builder.move_to(first);
                stroke_builder.move_to(first);

                for &(vx, vy) in &vertices[1..] {
                    let pt = point(px(vx), px(vy));
                    fill_builder.line_to(pt);
                    stroke_builder.line_to(pt);
                }

                fill_builder.close();
                stroke_builder.close();

                if let Ok(path) = fill_builder.build() {
                    window.paint_path(path, fill_color);
                }
                if let Ok(path) = stroke_builder.build() {
                    window.paint_path(path, border_color);
                }
            }
        }
    }
}

fn paint_spokes(
    data: &MapRenderData,
    solution: &DistrictingSolution,
    screen_points: &[(f32, f32)],
    palette: &MapPalette,
    window: &mut Window,
) {
    for (d_idx, district) in solution.districts.iter().enumerate() {
        let Some(&(hx, hy)) = screen_points.get(district.hub_station.0) else {
            continue;
        };

        let (alpha, line_width) = match data.selected_district {
            Some(sel) if sel == d_idx => (palette.selected_spoke_alpha, 1.8),
            Some(_) => (palette.dimmed_spoke_alpha, 0.9),
            None => (palette.spoke_alpha, 1.1),
        };

        let mut builder = PathBuilder::stroke(px(line_width));
        let hub_pt = point(px(hx), px(hy));
        let mut has_segments = false;

        for &member in &district.member_stations {
            if member == district.hub_station {
                continue;
            }
            if let Some(&(mx, my)) = screen_points.get(member.0) {
                builder.move_to(hub_pt);
                builder.line_to(point(px(mx), px(my)));
                has_segments = true;
            }
        }

        if has_segments {
            if let Ok(path) = builder.build() {
                window.paint_path(path, district_color(d_idx).alpha(alpha));
            }
        }
    }
}

#[allow(clippy::cast_precision_loss)]
fn paint_stations(
    bounds: Bounds<Pixels>,
    viewport: &MapViewport,
    prepared: &PaintPrepared,
    palette: &MapPalette,
    window: &mut Window,
) {
    let min_x = f32::from(bounds.origin.x) - 18.0;
    let max_x = f32::from(bounds.origin.x + bounds.size.width) + 18.0;
    let min_y = f32::from(bounds.origin.y) - 18.0;
    let max_y = f32::from(bounds.origin.y + bounds.size.height) + 18.0;
    let zoom_scale = viewport.zoom.sqrt().clamp(0.85, 1.45);
    let max_act = (prepared.max_activity as f32).max(1.0);
    let is_idle = prepared.data.solution.is_none();

    for (idx, station) in prepared.data.stations.iter().enumerate() {
        let Some(&(sx, sy)) = prepared.screen_points.get(idx) else {
            continue;
        };
        if sx < min_x || sx > max_x || sy < min_y || sy > max_y {
            continue;
        }

        let district_idx = prepared.station_to_district.get(idx).copied().flatten();
        let mut color = match prepared.data.color_mode {
            MapColorMode::District => district_idx.map_or(palette.unsolved_station, district_color),
            MapColorMode::Priority => priority_color(station.priority),
            MapColorMode::NetFlow => net_flow_color(station.net_flow(), prepared.max_abs_flow),
        };

        let is_dimmed = !is_idle
            && prepared
                .data
                .selected_district
                .is_some_and(|sel| district_idx != Some(sel));
        if is_dimmed {
            color = color.alpha(0.24);
        }

        let activity_ratio = (station.total_activity().max(0) as f32 / max_act).clamp(0.0, 1.0);
        let mut radius = if is_idle {
            (2.6 + 2.6 * activity_ratio) * zoom_scale
        } else {
            (3.0 + 2.0 * activity_ratio) * zoom_scale
        };

        if is_idle {
            let glow_r = radius + (2.2 + 5.2 * activity_ratio) * zoom_scale;
            let glow_alpha = palette.idle_station_glow.a * (0.25 + 0.75 * activity_ratio);
            window.paint_quad(quad(
                Bounds::from_corners(
                    point(px(sx - glow_r), px(sy - glow_r)),
                    point(px(sx + glow_r), px(sy + glow_r)),
                ),
                px(glow_r),
                palette.idle_station_glow.alpha(glow_alpha),
                px(0.0),
                Hsla::transparent_black(),
                BorderStyle::Solid,
            ));
        }

        let is_hovered = prepared.data.hovered_station == Some(idx);

        if is_hovered {
            radius += 2.4;
            let ring_r = radius + 3.2;
            window.paint_quad(quad(
                Bounds::from_corners(
                    point(px(sx - ring_r), px(sy - ring_r)),
                    point(px(sx + ring_r), px(sy + ring_r)),
                ),
                px(ring_r),
                Hsla::transparent_black(),
                px(2.0),
                palette.tooltip_fg,
                BorderStyle::Solid,
            ));
        }

        let outline_color = if is_dimmed {
            palette.station_outline.alpha(0.24)
        } else {
            palette.station_outline
        };

        window.paint_quad(quad(
            Bounds::from_corners(
                point(px(sx - radius), px(sy - radius)),
                point(px(sx + radius), px(sy + radius)),
            ),
            px(radius),
            color,
            px(1.0),
            outline_color,
            BorderStyle::Solid,
        ));
    }
}

fn paint_hub_markers(
    data: &MapRenderData,
    solution: &DistrictingSolution,
    screen_points: &[(f32, f32)],
    palette: &MapPalette,
    window: &mut Window,
) {
    for (d_idx, district) in solution.districts.iter().enumerate() {
        let Some(&(hx, hy)) = screen_points.get(district.hub_station.0) else {
            continue;
        };

        let is_selected = data.selected_district == Some(d_idx);
        let is_dimmed = data.selected_district.is_some() && !is_selected;
        let color = district_color(d_idx);

        let halo_r = if is_selected { 15.0 } else { 11.5 };
        let halo_color = if is_dimmed {
            color.alpha(0.10)
        } else {
            color.alpha(0.28)
        };
        window.paint_quad(quad(
            Bounds::from_corners(
                point(px(hx - halo_r), px(hy - halo_r)),
                point(px(hx + halo_r), px(hy + halo_r)),
            ),
            px(halo_r),
            halo_color,
            px(1.0),
            palette.hub_halo,
            BorderStyle::Solid,
        ));

        let outer_r = if is_selected { 8.5 } else { 7.0 };
        let inner_r = outer_r * 0.44;
        let vertices = [
            (hx, hy - outer_r),
            (hx + inner_r, hy - inner_r),
            (hx + outer_r, hy),
            (hx + inner_r, hy + inner_r),
            (hx, hy + outer_r),
            (hx - inner_r, hy + inner_r),
            (hx - outer_r, hy),
            (hx - inner_r, hy - inner_r),
        ];

        let mut fill_builder = PathBuilder::fill();
        let mut stroke_builder = PathBuilder::stroke(px(1.5));
        let start = point(px(vertices[0].0), px(vertices[0].1));
        fill_builder.move_to(start);
        stroke_builder.move_to(start);

        for &(vx, vy) in &vertices[1..] {
            let pt = point(px(vx), px(vy));
            fill_builder.line_to(pt);
            stroke_builder.line_to(pt);
        }
        fill_builder.close();
        stroke_builder.close();

        let fill_color = if is_dimmed { color.alpha(0.45) } else { color };
        if let Ok(path) = fill_builder.build() {
            window.paint_path(path, fill_color);
        }
        if let Ok(path) = stroke_builder.build() {
            window.paint_path(path, palette.hub_core_ring);
        }
    }
}

fn paint_scale_bar_overlay(
    bounds: Bounds<Pixels>,
    projection: &GeoProjection,
    viewport: &MapViewport,
    palette: &MapPalette,
    window: &mut Window,
    cx: &mut App,
) {
    let width = f32::from(bounds.size.width);
    let height = f32::from(bounds.size.height);
    if width < 260.0 || height < 80.0 {
        return;
    }

    let scale_bar = compute_scale_bar(projection, viewport, (width, height), MAX_SCALE_BAR_PX);
    let origin_x = f32::from(bounds.origin.x);
    let origin_y = f32::from(bounds.origin.y);

    let label_text: SharedString = scale_bar.label.into();
    let font = Font {
        weight: FontWeight::MEDIUM,
        ..Font::default()
    };
    let label_run = TextRun {
        len: label_text.len(),
        font,
        color: palette.scale_bar_fg,
        background_color: None,
        underline: None,
        strikethrough: None,
    };

    let shaped_label = window
        .text_system()
        .shape_line(label_text, px(10.5), &[label_run], None);

    let pill_w = scale_bar.width_px + f32::from(shaped_label.width()) + 24.0;
    let pill_h = 26.0;
    let pill_x = origin_x + 126.0;
    let pill_y = origin_y + height - 42.0;

    window.paint_quad(quad(
        Bounds::from_corners(
            point(px(pill_x), px(pill_y)),
            point(px(pill_x + pill_w), px(pill_y + pill_h)),
        ),
        px(7.0),
        palette.scale_bar_bg,
        px(1.0),
        palette.scale_bar_border,
        BorderStyle::Solid,
    ));

    let bar_x = pill_x + 9.0;
    let bar_y = origin_y + height - 25.0;
    let mut bar_builder = PathBuilder::stroke(px(1.5));
    bar_builder.move_to(point(px(bar_x), px(bar_y - 4.0)));
    bar_builder.line_to(point(px(bar_x), px(bar_y)));
    bar_builder.line_to(point(px(bar_x + scale_bar.width_px), px(bar_y)));
    bar_builder.line_to(point(px(bar_x + scale_bar.width_px), px(bar_y - 4.0)));
    if let Ok(path) = bar_builder.build() {
        window.paint_path(path, palette.scale_bar_fg);
    }

    let _ = shaped_label.paint(
        point(px(bar_x + scale_bar.width_px + 6.0), px(pill_y + 6.0)),
        px(14.0),
        TextAlign::Left,
        None,
        window,
        cx,
    );
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn build_tooltip_lines(
    prepared: &PaintPrepared,
    st_idx: usize,
    station: &Station,
    palette: &MapPalette,
) -> Vec<(SharedString, Hsla, FontWeight)> {
    let priority_label = match station.priority {
        PriorityTier::Tier1 => "Tier 1 (Critical)",
        PriorityTier::Tier2 => "Tier 2 (High)",
        PriorityTier::Tier3 => "Tier 3 (Medium)",
        PriorityTier::Tier4 => "Tier 4 (Low)",
    };

    let header: SharedString = format!("Station #{}  •  {}", station.id.0, priority_label).into();
    let flow_line: SharedString = format!(
        "Net flow: {}  (in {} / out {})",
        station.net_flow(),
        station.r_plus,
        station.r_minus
    )
    .into();

    let mut lines = vec![
        (header, palette.tooltip_fg, FontWeight::SEMIBOLD),
        (flow_line, palette.tooltip_muted_fg, FontWeight::NORMAL),
    ];

    if let (Some(solution), Some(d_idx)) = (
        prepared.data.solution.as_ref(),
        prepared.station_to_district.get(st_idx).copied().flatten(),
    ) {
        if let Some(district) = solution.districts.get(d_idx) {
            let hub_station = &prepared.data.stations[district.hub_station.0];
            let dist_m = haversine_meters(
                station.lat,
                station.lon,
                hub_station.lat,
                hub_station.lon,
            )
            .round() as u32;
            let role = if district.hub_station.0 == st_idx {
                format!("District #{}  •  Hub Station", d_idx + 1)
            } else {
                format!(
                    "District #{}  •  Hub #{} ({} m)",
                    d_idx + 1,
                    hub_station.id.0,
                    dist_m
                )
            };
            lines.push((role.into(), district_color(d_idx), FontWeight::MEDIUM));
        }
    }

    lines
}

fn paint_hover_tooltip(
    bounds: Bounds<Pixels>,
    prepared: &PaintPrepared,
    palette: &MapPalette,
    window: &mut Window,
    cx: &mut App,
) {
    let Some(st_idx) = prepared.data.hovered_station else {
        return;
    };
    let Some(station) = prepared.data.stations.get(st_idx) else {
        return;
    };
    let Some(&(sx, sy)) = prepared.screen_points.get(st_idx) else {
        return;
    };

    let lines = build_tooltip_lines(prepared, st_idx, station, palette);
    let mut shaped_lines = Vec::with_capacity(lines.len());
    let mut max_text_w: f32 = 0.0;
    for (text, color, weight) in lines {
        let font = Font {
            weight,
            ..Font::default()
        };
        let run = TextRun {
            len: text.len(),
            font,
            color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let shaped = window
            .text_system()
            .shape_line(text, px(11.5), &[run], None);
        max_text_w = max_text_w.max(f32::from(shaped.width()));
        shaped_lines.push(shaped);
    }

    let pad_x = 11.0;
    let pad_y = 8.0;
    let row_h = 16.0;
    let tooltip_w = max_text_w + pad_x * 2.0;
    let line_count = u16::try_from(shaped_lines.len()).unwrap_or(u16::MAX);
    let tooltip_h = f32::from(line_count) * row_h + pad_y * 2.0;

    let min_x = f32::from(bounds.origin.x) + 12.0;
    let max_x = (f32::from(bounds.origin.x + bounds.size.width) - tooltip_w - 12.0).max(min_x);
    let min_y = f32::from(bounds.origin.y) + 12.0;
    let max_y = (f32::from(bounds.origin.y + bounds.size.height) - tooltip_h - 12.0).max(min_y);

    let tip_x = (sx + 14.0).clamp(min_x, max_x);
    let tip_y = (sy - tooltip_h - 10.0).clamp(min_y, max_y);

    window.paint_quad(quad(
        Bounds::from_corners(
            point(px(tip_x), px(tip_y)),
            point(px(tip_x + tooltip_w), px(tip_y + tooltip_h)),
        ),
        px(10.0),
        palette.tooltip_bg,
        px(1.0),
        palette.tooltip_border,
        BorderStyle::Solid,
    ));

    let mut row_y = tip_y + pad_y;
    for shaped in &shaped_lines {
        let _ = shaped.paint(
            point(px(tip_x + pad_x), px(row_y)),
            px(row_h),
            TextAlign::Left,
            None,
            window,
            cx,
        );
        row_y += row_h;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::geometry::CDMX_NEIGHBORHOODS;

    fn rects_overlap(a: ScreenLabelRect, b: ScreenLabelRect) -> bool {
        a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height
    }

    #[test]
    fn filter_non_overlapping_labels_deduplicates_collisions_and_keeps_separated() {
        let candidates = [
            ScreenLabelRect {
                x: 100.0,
                y: 100.0,
                width: 70.0,
                height: 18.0,
            },
            // Overlaps first within 10px padding.
            ScreenLabelRect {
                x: 175.0,
                y: 104.0,
                width: 60.0,
                height: 18.0,
            },
            // Clearly separated horizontally (> 10px gap).
            ScreenLabelRect {
                x: 200.0,
                y: 100.0,
                width: 60.0,
                height: 18.0,
            },
        ];

        assert_eq!(filter_non_overlapping_labels(&candidates, 10.0), vec![0, 2]);
        assert_eq!(filter_non_overlapping_labels(&candidates, 2.0), vec![0, 1]);
    }

    #[test]
    fn filter_non_overlapping_labels_deduplicates_cdmx_cluster_at_1x_and_reveals_on_zoom() {
        let bounds = GeoBounds {
            min_lat: 19.36,
            max_lat: 19.45,
            min_lon: -99.21,
            max_lon: -99.13,
        };
        let projection = GeoProjection::from_bounds(bounds);
        let canvas_w = 900.0_f32;
        let canvas_h = 700.0_f32;
        let pill_h = 18.0_f32;

        let build_rects = |zoom: f32| -> Vec<ScreenLabelRect> {
            let viewport = MapViewport {
                zoom,
                pan_x: 0.0,
                pan_y: 0.0,
            };
            visible_neighborhoods(&bounds)
                .into_iter()
                .map(|label| {
                    let (wx, wy) = projection.project(label.lat, label.lon);
                    let (sx, sy) = viewport.world_to_screen(wx, wy, canvas_w, canvas_h);
                    #[allow(clippy::cast_precision_loss)]
                    let pill_w = (label.name.len() as f32) * 6.5 + 14.0;
                    ScreenLabelRect {
                        x: sx - pill_w * 0.5,
                        y: sy - pill_h * 0.5,
                        width: pill_w,
                        height: pill_h,
                    }
                })
                .collect()
        };

        let rects_1x = build_rects(1.0);
        let kept_1x = filter_non_overlapping_labels(&rects_1x, LABEL_COLLISION_PADDING_PX);
        assert!(kept_1x.len() < rects_1x.len());
        for i in 0..kept_1x.len() {
            for j in (i + 1)..kept_1x.len() {
                assert!(!rects_overlap(rects_1x[kept_1x[i]], rects_1x[kept_1x[j]]));
            }
        }

        let rects_zoomed = build_rects(4.5);
        let kept_zoomed = filter_non_overlapping_labels(&rects_zoomed, LABEL_COLLISION_PADDING_PX);
        assert_eq!(kept_zoomed.len(), CDMX_NEIGHBORHOODS.len());
    }
}
