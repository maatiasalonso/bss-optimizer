use bss_domain::Station;

/// Minimum allowed zoom multiplier for [`MapViewport`].
pub const MIN_ZOOM: f32 = 0.7;

/// Maximum allowed zoom multiplier for [`MapViewport`].
pub const MAX_ZOOM: f32 = 12.0;

/// Minimum angular span (degrees) used when a dataset contains a single
/// station or coincident points so projection math never divides by zero.
const MIN_DEGREE_SPAN: f64 = 0.005;

/// Earth's mean radius in meters (WGS-84 spherical approximation).
const EARTH_RADIUS_METERS: f64 = 6_371_000.0;

/// Clean rounded distance ticks in meters for the dynamic map scale bar.
const SCALE_BAR_TICKS_METERS: [u32; 6] = [100, 250, 500, 1000, 2000, 5000];

/// Tolerance for deduplicating near-identical vertices before computing a hull.
const HULL_DEDUP_EPSILON: f32 = 1e-6;

/// Named Mexico City neighborhood anchor placed on the cartographic canvas.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NeighborhoodLabel {
    pub name: &'static str,
    pub lat: f64,
    pub lon: f64,
}

/// Static Mexico City ECOBICI neighborhood anchor labels.
pub const CDMX_NEIGHBORHOODS: &[NeighborhoodLabel] = &[
    NeighborhoodLabel {
        name: "Polanco",
        lat: 19.4330,
        lon: -99.1940,
    },
    NeighborhoodLabel {
        name: "Reforma",
        lat: 19.4270,
        lon: -99.1677,
    },
    NeighborhoodLabel {
        name: "Roma Norte",
        lat: 19.4195,
        lon: -99.1620,
    },
    NeighborhoodLabel {
        name: "Condesa",
        lat: 19.4115,
        lon: -99.1745,
    },
    NeighborhoodLabel {
        name: "Juarez",
        lat: 19.4265,
        lon: -99.1585,
    },
    NeighborhoodLabel {
        name: "Centro",
        lat: 19.4326,
        lon: -99.1380,
    },
    NeighborhoodLabel {
        name: "Anzures",
        lat: 19.4320,
        lon: -99.1775,
    },
    NeighborhoodLabel {
        name: "Cuauhtemoc",
        lat: 19.4295,
        lon: -99.1660,
    },
    NeighborhoodLabel {
        name: "Napoles",
        lat: 19.3945,
        lon: -99.1765,
    },
    NeighborhoodLabel {
        name: "Del Valle",
        lat: 19.3810,
        lon: -99.1670,
    },
    NeighborhoodLabel {
        name: "San Rafael",
        lat: 19.4385,
        lon: -99.1610,
    },
    NeighborhoodLabel {
        name: "Roma Sur",
        lat: 19.4055,
        lon: -99.1615,
    },
];

/// Geographic bounding box in WGS-84 decimal degrees.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GeoBounds {
    pub min_lat: f64,
    pub max_lat: f64,
    pub min_lon: f64,
    pub max_lon: f64,
}

impl GeoBounds {
    /// Computes padded geographic bounds from a slice of stations.
    /// Returns `None` if `stations` is empty or has no finite coordinates.
    #[must_use]
    pub fn from_stations(stations: &[Station], padding_ratio: f64) -> Option<Self> {
        let mut min_lat = f64::INFINITY;
        let mut max_lat = f64::NEG_INFINITY;
        let mut min_lon = f64::INFINITY;
        let mut max_lon = f64::NEG_INFINITY;
        let mut has_valid = false;

        for station in stations {
            if !station.lat.is_finite() || !station.lon.is_finite() {
                continue;
            }
            has_valid = true;
            min_lat = min_lat.min(station.lat);
            max_lat = max_lat.max(station.lat);
            min_lon = min_lon.min(station.lon);
            max_lon = max_lon.max(station.lon);
        }

        if !has_valid {
            return None;
        }

        let lat_span = (max_lat - min_lat).max(MIN_DEGREE_SPAN);
        let lon_span = (max_lon - min_lon).max(MIN_DEGREE_SPAN);
        let pad_factor = padding_ratio.max(0.0);
        let lat_pad = lat_span * pad_factor;
        let lon_pad = lon_span * pad_factor;

        let center_lat = f64::midpoint(min_lat, max_lat);
        let center_lon = f64::midpoint(min_lon, max_lon);

        Some(Self {
            min_lat: center_lat - 0.5 * lat_span - lat_pad,
            max_lat: center_lat + 0.5 * lat_span + lat_pad,
            min_lon: center_lon - 0.5 * lon_span - lon_pad,
            max_lon: center_lon + 0.5 * lon_span + lon_pad,
        })
    }

    /// Returns `true` if `(lat, lon)` falls inside these bounds (inclusive).
    #[must_use]
    pub fn contains(&self, lat: f64, lon: f64) -> bool {
        lat >= self.min_lat && lat <= self.max_lat && lon >= self.min_lon && lon <= self.max_lon
    }

    /// Returns the geographic center `(center_lat, center_lon)` of these bounds.
    #[must_use]
    pub fn center(&self) -> (f64, f64) {
        (
            f64::midpoint(self.min_lat, self.max_lat),
            f64::midpoint(self.min_lon, self.max_lon),
        )
    }
}

/// Filters [`CDMX_NEIGHBORHOODS`] to labels that lie within `bounds` so
/// non-CDMX custom datasets do not display misplaced labels.
#[must_use]
pub fn visible_neighborhoods(bounds: &GeoBounds) -> Vec<&'static NeighborhoodLabel> {
    CDMX_NEIGHBORHOODS
        .iter()
        .filter(|label| bounds.contains(label.lat, label.lon))
        .collect()
}

/// Aspect-corrected equirectangular projection mapping `(lat, lon)` into
/// normalized `[0, 1] x [0, 1]` world coordinates with north pointing up (`-Y`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GeoProjection {
    bounds: GeoBounds,
    cos_center_lat: f64,
    max_span: f64,
    x_offset: f64,
    y_offset: f64,
}

impl GeoProjection {
    /// Builds an aspect-corrected projection centered on `bounds`.
    #[must_use]
    pub fn from_bounds(bounds: GeoBounds) -> Self {
        let (center_lat, _) = bounds.center();
        // Clamp cosine away from zero so extreme polar coordinates remain finite.
        let cos_center_lat = center_lat.to_radians().cos().abs().max(1e-6);

        let lon_span = ((bounds.max_lon - bounds.min_lon) * cos_center_lat).max(1e-9);
        let lat_span = (bounds.max_lat - bounds.min_lat).max(1e-9);
        let max_span = lon_span.max(lat_span);

        let x_offset = 0.5 * (1.0 - lon_span / max_span);
        let y_offset = 0.5 * (1.0 - lat_span / max_span);

        Self {
            bounds,
            cos_center_lat,
            max_span,
            x_offset,
            y_offset,
        }
    }

    /// Returns the underlying geographic bounds.
    #[must_use]
    pub const fn bounds(&self) -> GeoBounds {
        self.bounds
    }

    /// Projects `(lat, lon)` into normalized `[0, 1]` world coordinates.
    #[must_use]
    // Reason: screen/GPU world coordinates are `f32` normalized in `[0.0, 1.0]`.
    #[allow(clippy::cast_possible_truncation)]
    pub fn project(&self, lat: f64, lon: f64) -> (f32, f32) {
        let world_x =
            self.x_offset + ((lon - self.bounds.min_lon) * self.cos_center_lat) / self.max_span;
        let world_y = self.y_offset + (self.bounds.max_lat - lat) / self.max_span;
        (world_x as f32, world_y as f32)
    }

    /// Inverse-projects normalized world coordinates `(world_x, world_y)` back
    /// into `(lat, lon)` degrees.
    #[must_use]
    pub fn unproject(&self, world_x: f32, world_y: f32) -> (f64, f64) {
        let lon = self.bounds.min_lon
            + ((f64::from(world_x) - self.x_offset) * self.max_span) / self.cos_center_lat;
        let lat = self.bounds.max_lat - (f64::from(world_y) - self.y_offset) * self.max_span;
        (lat, lon)
    }

    /// Ground distance in meters represented by `1.0` normalized world unit
    /// at the projection's center latitude.
    #[must_use]
    pub fn meters_per_world_unit(&self) -> f64 {
        let (center_lat, center_lon) = self.bounds.center();
        let d_lon = self.max_span / self.cos_center_lat;
        haversine_meters(center_lat, center_lon, center_lat, center_lon + d_lon)
    }
}

/// Interactive pan/zoom viewport in canvas-local pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MapViewport {
    pub zoom: f32,
    pub pan_x: f32,
    pub pan_y: f32,
}

impl Default for MapViewport {
    fn default() -> Self {
        Self {
            zoom: 1.0,
            pan_x: 0.0,
            pan_y: 0.0,
        }
    }
}

impl MapViewport {
    /// Resets zoom and pan so the projected bounds fit centered in the canvas.
    pub fn fit_to_bounds(&mut self) {
        self.zoom = 1.0;
        self.pan_x = 0.0;
        self.pan_y = 0.0;
    }

    /// Translates the viewport by `(dx, dy)` screen pixels.
    pub fn pan_by(&mut self, dx: f32, dy: f32) {
        self.pan_x += dx;
        self.pan_y += dy;
    }

    /// Scales `zoom` by `factor` (clamped to `[MIN_ZOOM, MAX_ZOOM]`) while
    /// keeping the world point under `(cursor_x, cursor_y)` stationary.
    pub fn zoom_at_cursor(
        &mut self,
        factor: f32,
        cursor_x: f32,
        cursor_y: f32,
        canvas_width: f32,
        canvas_height: f32,
    ) {
        if !factor.is_finite() || factor <= 0.0 {
            return;
        }
        let new_zoom = (self.zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        let base_scale = canvas_base_scale(canvas_width, canvas_height);
        let (world_x, world_y) =
            self.screen_to_world(cursor_x, cursor_y, canvas_width, canvas_height);

        self.zoom = new_zoom;
        self.pan_x = cursor_x - canvas_width * 0.5 - (world_x - 0.5) * base_scale * new_zoom;
        self.pan_y = cursor_y - canvas_height * 0.5 - (world_y - 0.5) * base_scale * new_zoom;
    }

    /// Maps normalized world coordinates `(world_x, world_y)` to canvas-local
    /// pixel coordinates `(screen_x, screen_y)`.
    #[must_use]
    pub fn world_to_screen(
        &self,
        world_x: f32,
        world_y: f32,
        canvas_width: f32,
        canvas_height: f32,
    ) -> (f32, f32) {
        let base_scale = canvas_base_scale(canvas_width, canvas_height);
        let scale = base_scale * self.zoom;
        let screen_x = (world_x - 0.5) * scale + canvas_width * 0.5 + self.pan_x;
        let screen_y = (world_y - 0.5) * scale + canvas_height * 0.5 + self.pan_y;
        (screen_x, screen_y)
    }

    /// Maps canvas-local pixel coordinates `(screen_x, screen_y)` back to
    /// normalized world coordinates `(world_x, world_y)`.
    #[must_use]
    pub fn screen_to_world(
        &self,
        screen_x: f32,
        screen_y: f32,
        canvas_width: f32,
        canvas_height: f32,
    ) -> (f32, f32) {
        let base_scale = canvas_base_scale(canvas_width, canvas_height);
        let scale = (base_scale * self.zoom).max(1e-6);
        let world_x = 0.5 + (screen_x - canvas_width * 0.5 - self.pan_x) / scale;
        let world_y = 0.5 + (screen_y - canvas_height * 0.5 - self.pan_y) / scale;
        (world_x, world_y)
    }
}

#[inline]
fn canvas_base_scale(canvas_width: f32, canvas_height: f32) -> f32 {
    canvas_width.min(canvas_height).max(1.0)
}

/// Computes the 2D convex hull of `points` using Andrew's monotone chain.
///
/// Handles degenerate inputs cleanly with zero panics:
/// - `0` points -> empty vector
/// - `1` point -> 1 point
/// - `2` points or collinear clusters -> 2 endpoint vertices
#[must_use]
pub fn convex_hull(points: &[(f32, f32)]) -> Vec<(f32, f32)> {
    let mut sorted: Vec<(f32, f32)> = points
        .iter()
        .copied()
        .filter(|(x, y)| x.is_finite() && y.is_finite())
        .collect();

    if sorted.is_empty() {
        return Vec::new();
    }

    sorted.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.total_cmp(&b.1)));

    let mut unique: Vec<(f32, f32)> = Vec::with_capacity(sorted.len());
    for pt in sorted {
        let is_duplicate = unique.last().is_some_and(|prev| {
            (prev.0 - pt.0).abs() <= HULL_DEDUP_EPSILON
                && (prev.1 - pt.1).abs() <= HULL_DEDUP_EPSILON
        });
        if !is_duplicate {
            unique.push(pt);
        }
    }

    if unique.len() <= 2 {
        return unique;
    }

    let mut lower: Vec<(f32, f32)> = Vec::with_capacity(unique.len());
    for &pt in &unique {
        while lower.len() >= 2
            && cross_product(lower[lower.len() - 2], lower[lower.len() - 1], pt) <= 0.0
        {
            lower.pop();
        }
        lower.push(pt);
    }

    let mut upper: Vec<(f32, f32)> = Vec::with_capacity(unique.len());
    for &pt in unique.iter().rev() {
        while upper.len() >= 2
            && cross_product(upper[upper.len() - 2], upper[upper.len() - 1], pt) <= 0.0
        {
            upper.pop();
        }
        upper.push(pt);
    }

    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

#[inline]
fn cross_product(origin: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f64 {
    let ax = f64::from(a.0) - f64::from(origin.0);
    let ay = f64::from(a.1) - f64::from(origin.1);
    let bx = f64::from(b.0) - f64::from(origin.0);
    let by = f64::from(b.1) - f64::from(origin.1);
    ax * by - ay * bx
}

/// Finds the index into `stations` of the closest station within
/// `max_radius_px` of `(cursor_x, cursor_y)` in canvas-local pixels.
#[must_use]
pub fn nearest_station(
    stations: &[Station],
    projection: &GeoProjection,
    viewport: &MapViewport,
    canvas_size: (f32, f32),
    cursor_x: f32,
    cursor_y: f32,
    max_radius_px: f32,
) -> Option<usize> {
    if max_radius_px <= 0.0 || !cursor_x.is_finite() || !cursor_y.is_finite() {
        return None;
    }

    let max_dist_sq = max_radius_px * max_radius_px;
    let mut best: Option<(usize, f32)> = None;

    for (idx, station) in stations.iter().enumerate() {
        let (wx, wy) = projection.project(station.lat, station.lon);
        let (sx, sy) = viewport.world_to_screen(wx, wy, canvas_size.0, canvas_size.1);
        let dx = sx - cursor_x;
        let dy = sy - cursor_y;
        let dist_sq = dx * dx + dy * dy;

        if dist_sq <= max_dist_sq && best.is_none_or(|(_, best_d2)| dist_sq < best_d2) {
            best = Some((idx, dist_sq));
        }
    }

    best.map(|(idx, _)| idx)
}

/// Dynamic cartographic scale bar specification in screen pixels and meters.
#[derive(Debug, Clone, PartialEq)]
pub struct ScaleBar {
    pub label: String,
    pub width_px: f32,
    pub meters: u32,
}

/// Computes a snapped scale bar fitting within `max_bar_px` at the current
/// projection and viewport zoom.
#[must_use]
// Reason: pixel width and meter tick conversions are bounded UI quantities.
#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
pub fn compute_scale_bar(
    projection: &GeoProjection,
    viewport: &MapViewport,
    canvas_size: (f32, f32),
    max_bar_px: f32,
) -> ScaleBar {
    let clamped_max_px = max_bar_px.max(24.0);
    let base_scale = f64::from(canvas_base_scale(canvas_size.0, canvas_size.1));
    let pixels_per_world = base_scale * f64::from(viewport.zoom.max(MIN_ZOOM));
    let meters_per_world = projection.meters_per_world_unit().max(1.0);
    let pixels_per_meter = pixels_per_world / meters_per_world;
    let max_meters = f64::from(clamped_max_px) / pixels_per_meter;

    let selected_meters = SCALE_BAR_TICKS_METERS
        .iter()
        .copied()
        .rev()
        .find(|&tick| f64::from(tick) <= max_meters)
        .unwrap_or(SCALE_BAR_TICKS_METERS[0]);

    let raw_width_px = (f64::from(selected_meters) * pixels_per_meter) as f32;
    let width_px = raw_width_px.clamp(1.0, clamped_max_px);
    let label = if selected_meters >= 1000 {
        format!("{} km", selected_meters / 1000)
    } else {
        format!("{selected_meters} m")
    };

    ScaleBar {
        label,
        width_px,
        meters: selected_meters,
    }
}

/// Computes great-circle distance in meters between two WGS-84 coordinates.
#[must_use]
pub fn haversine_meters(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let lat1_rad = lat1.to_radians();
    let lat2_rad = lat2.to_radians();
    let d_lat = (lat2 - lat1).to_radians();
    let d_lon = (lon2 - lon1).to_radians();

    let sin_d_lat = (d_lat * 0.5).sin();
    let sin_d_lon = (d_lon * 0.5).sin();
    let a = sin_d_lat * sin_d_lat + lat1_rad.cos() * lat2_rad.cos() * sin_d_lon * sin_d_lon;
    let c = 2.0 * a.sqrt().atan2((1.0 - a).max(0.0).sqrt());
    EARTH_RADIUS_METERS * c
}

#[cfg(test)]
mod tests {
    use super::*;
    use bss_domain::{PriorityTier, StationId, StationIndex};

    fn make_station(idx: usize, lat: f64, lon: f64) -> Station {
        Station {
            index: StationIndex(idx),
            id: StationId(idx + 1),
            lat,
            lon,
            r_plus: 10,
            r_minus: 12,
            priority: PriorityTier::Tier2,
            priority_vector: [0, 1, 0, 0],
        }
    }

    fn cdmx_bounds() -> GeoBounds {
        GeoBounds {
            min_lat: 19.358,
            max_lat: 19.444,
            min_lon: -99.208,
            max_lon: -99.131,
        }
    }

    #[test]
    fn projection_preserves_cdmx_aspect_ratio_and_round_trips() {
        let bounds = cdmx_bounds();
        let proj = GeoProjection::from_bounds(bounds);

        // Two points separated by equal metric ground distance in N-S vs E-W
        // should map to nearly identical world-space spans.
        let center_lat: f64 = 19.401;
        let center_lon: f64 = -99.1695;
        let d_lat: f64 = 0.01;
        let d_lon = d_lat / center_lat.to_radians().cos();

        let (x0, y0) = proj.project(center_lat, center_lon);
        let (x_east, y_east) = proj.project(center_lat, center_lon + d_lon);
        let (x_north, y_north) = proj.project(center_lat + d_lat, center_lon);

        let dx_east = (x_east - x0).abs();
        let dy_north = (y_north - y0).abs();
        assert!((dx_east - dy_north).abs() < 1e-4);
        assert!((y_east - y0).abs() < 1e-6);
        assert!((x_north - x0).abs() < 1e-6);

        // Round-trip world <-> screen across CDMX corners and viewport transforms.
        let mut viewport = MapViewport::default();
        viewport.zoom_at_cursor(2.5, 420.0, 310.0, 1024.0, 768.0);
        viewport.pan_by(-35.0, 18.0);

        for (lat, lon) in [
            (bounds.min_lat, bounds.min_lon),
            (bounds.max_lat, bounds.max_lon),
            (center_lat, center_lon),
            (19.4270, -99.1677),
        ] {
            let (wx, wy) = proj.project(lat, lon);
            assert!((0.0..=1.0).contains(&wx));
            assert!((0.0..=1.0).contains(&wy));

            let (sx, sy) = viewport.world_to_screen(wx, wy, 1024.0, 768.0);
            let round_world = viewport.screen_to_world(sx, sy, 1024.0, 768.0);
            assert!((wx - round_world.0).abs() < 1e-4);
            assert!((wy - round_world.1).abs() < 1e-4);

            let (lat_back, lon_back) = proj.unproject(round_world.0, round_world.1);
            assert!((lat - lat_back).abs() < 1e-4);
            assert!((lon - lon_back).abs() < 1e-4);
        }
    }

    #[test]
    fn zoom_at_cursor_keeps_world_point_stationary_and_fit_resets() {
        let mut viewport = MapViewport::default();
        let canvas = (1200.0, 800.0);
        let cursor = (740.0, 290.0);

        let before = viewport.screen_to_world(cursor.0, cursor.1, canvas.0, canvas.1);
        viewport.zoom_at_cursor(3.0, cursor.0, cursor.1, canvas.0, canvas.1);
        let after = viewport.screen_to_world(cursor.0, cursor.1, canvas.0, canvas.1);

        assert!((before.0 - after.0).abs() < 1e-5);
        assert!((before.1 - after.1).abs() < 1e-5);
        assert!((viewport.zoom - 3.0).abs() < 1e-5);

        // Extreme zoom values are clamped.
        viewport.zoom_at_cursor(100.0, cursor.0, cursor.1, canvas.0, canvas.1);
        assert!((viewport.zoom - MAX_ZOOM).abs() < 1e-5);
        viewport.zoom_at_cursor(0.001, cursor.0, cursor.1, canvas.0, canvas.1);
        assert!((viewport.zoom - MIN_ZOOM).abs() < 1e-5);

        viewport.fit_to_bounds();
        assert!((viewport.zoom - 1.0).abs() < 1e-6);
        assert!((viewport.pan_x - 0.0).abs() < 1e-6);
        assert!((viewport.pan_y - 0.0).abs() < 1e-6);
    }

    #[test]
    fn convex_hull_handles_degenerate_and_clustered_inputs() {
        // 0 points
        assert_eq!(convex_hull(&[]), Vec::<(f32, f32)>::new());

        // 1 point
        assert_eq!(convex_hull(&[(0.2, 0.4)]), vec![(0.2, 0.4)]);

        // 2 points
        let two = convex_hull(&[(0.8, 0.3), (0.1, 0.9)]);
        assert_eq!(two.len(), 2);

        // Collinear points -> endpoints only
        let collinear = convex_hull(&[(0.0, 0.0), (0.25, 0.5), (0.5, 1.0), (1.0, 2.0)]);
        assert_eq!(collinear, vec![(0.0, 0.0), (1.0, 2.0)]);

        // Square with interior points -> exact 4 corners
        let square = convex_hull(&[
            (0.0, 0.0),
            (1.0, 0.0),
            (1.0, 1.0),
            (0.0, 1.0),
            (0.5, 0.5),
            (0.2, 0.8),
            (0.7, 0.3),
        ]);
        assert_eq!(square.len(), 4);

        // 50-point cluster -> non-empty bounded hull containing all points
        let cluster: Vec<(f32, f32)> = (0_u16..50)
            .map(|i| {
                let angle = f32::from(i) * 0.41;
                let radius = 0.1 + f32::from(i % 7) * 0.05;
                (0.5 + radius * angle.cos(), 0.5 + radius * angle.sin())
            })
            .collect();
        let hull = convex_hull(&cluster);
        assert!(hull.len() >= 3);
        assert!(hull.len() <= cluster.len());
    }

    #[test]
    fn hit_testing_finds_closest_station_within_threshold() {
        let stations = vec![
            make_station(0, 19.4200, -99.1700),
            make_station(1, 19.4250, -99.1650),
            make_station(2, 19.4000, -99.1800),
        ];
        let bounds = GeoBounds::from_stations(&stations, 0.1).expect("non-empty stations");
        let proj = GeoProjection::from_bounds(bounds);
        let viewport = MapViewport::default();
        let canvas = (800.0, 600.0);

        let (wx1, wy1) = proj.project(stations[1].lat, stations[1].lon);
        let (sx1, sy1) = viewport.world_to_screen(wx1, wy1, canvas.0, canvas.1);

        let hit = nearest_station(
            &stations,
            &proj,
            &viewport,
            canvas,
            sx1 + 3.0,
            sy1 - 2.0,
            12.0,
        );
        assert_eq!(hit, Some(1));

        let miss = nearest_station(&stations, &proj, &viewport, canvas, -500.0, -500.0, 12.0);
        assert_eq!(miss, None);
    }

    #[test]
    fn scale_bar_produces_valid_rounded_ticks_and_widths() {
        let bounds = cdmx_bounds();
        let proj = GeoProjection::from_bounds(bounds);
        let max_bar_px = 140.0;

        for zoom in [MIN_ZOOM, 1.0, 2.5, 6.0, MAX_ZOOM] {
            let viewport = MapViewport {
                zoom,
                pan_x: 0.0,
                pan_y: 0.0,
            };
            let bar = compute_scale_bar(&proj, &viewport, (1000.0, 800.0), max_bar_px);
            assert!(bar.width_px > 0.0);
            assert!(bar.width_px <= max_bar_px);
            assert!(SCALE_BAR_TICKS_METERS.contains(&bar.meters));
            assert_ne!(bar.label, "");
        }
    }

    #[test]
    fn neighborhood_labels_filter_outside_dataset_bounds() {
        let cdmx = cdmx_bounds();
        let visible_cdmx = visible_neighborhoods(&cdmx);
        assert_eq!(visible_cdmx.len(), CDMX_NEIGHBORHOODS.len());

        let elsewhere = GeoBounds {
            min_lat: 40.70,
            max_lat: 40.76,
            min_lon: -74.02,
            max_lon: -73.96,
        };
        assert_eq!(
            visible_neighborhoods(&elsewhere),
            Vec::<&NeighborhoodLabel>::new()
        );
    }
}
