use crate::application::ports::SpatialClustererPort;
use crate::domain::{CellIndex, Station, StationIndex};

/// The hand-made grid exists for this cell count only; any other count gets rows and columns over the bounding box.
pub(super) const LEGACY_GRID_CELL_COUNT: usize = 15;
/// Two cell edges closer than this are one line, and a shared stretch shorter than this is a corner. In degrees.
const SHARED_SIDE_TOLERANCE_DEGREES: f64 = 1e-9;

/// Two longitudes and two latitudes of one cell, in either order.
type GridBox = (f64, f64, f64, f64);

#[derive(Debug, Clone, Copy, Default)]
pub struct ManualGridClusterer;

impl SpatialClustererPort for ManualGridClusterer {
    fn algorithm_name(&self) -> &'static str {
        "Manual Geographic Grid (Legacy)"
    }

    fn partition(
        &self,
        stations: &[Station],
        num_clusters: usize,
        _seed: u64,
    ) -> Vec<Vec<StationIndex>> {
        if num_clusters != LEGACY_GRID_CELL_COUNT {
            return parameterized_grid(stations, num_clusters);
        }

        let mut partitions: Vec<Vec<StationIndex>> = vec![Vec::new(); num_clusters];

        let boxes = legacy_grid_boxes();

        for st in stations {
            let mut matched = false;
            for (z, &(x1, x2, y1, y2)) in boxes.iter().enumerate().take(num_clusters) {
                let (min_x, max_x) = if x1 < x2 { (x1, x2) } else { (x2, x1) };
                let (min_y, max_y) = if y1 < y2 { (y1, y2) } else { (y2, y1) };
                if st.lon >= min_x && st.lon <= max_x && st.lat >= min_y && st.lat <= max_y {
                    partitions[z].push(st.index);
                    matched = true;
                    break;
                }
            }
            if !matched {
                let mut closest_z = 0;
                let mut min_d = f64::INFINITY;
                for (z, &(x1, x2, y1, y2)) in boxes.iter().enumerate().take(num_clusters) {
                    let center_x = f64::midpoint(x1, x2);
                    let center_y = f64::midpoint(y1, y2);
                    let d2 = (st.lon - center_x).powi(2) + (st.lat - center_y).powi(2);
                    if d2 < min_d {
                        min_d = d2;
                        closest_z = z;
                    }
                }
                partitions[closest_z].push(st.index);
            }
        }

        // Fill any empty clusters
        for c in 0..num_clusters {
            if partitions[c].is_empty() {
                let mut max_c = 0;
                let mut max_len = 0;
                for (other, p) in partitions.iter().enumerate() {
                    if p.len() > max_len {
                        max_len = p.len();
                        max_c = other;
                    }
                }
                if max_len > 1 {
                    let st = partitions[max_c].pop().unwrap();
                    partitions[c].push(st);
                }
            }
        }

        partitions
    }
}

fn legacy_grid_boxes() -> [GridBox; LEGACY_GRID_CELL_COUNT] {
    let min_lat = 19.3582;
    let max_lat = 19.444_033;
    let med_lat = f64::midpoint(max_lat, min_lat);
    let quarter_lat = 19.42;
    let a = min_lat + (med_lat - min_lat) / 3.0;
    let b = a + (med_lat - min_lat) / 3.0;

    let min_long = -99.20781;
    let max_long = -99.13;
    let amp1 = (max_long - min_long) / 6.0;
    let l1 = min_long + amp1;
    let l2 = l1 + amp1;
    let l3 = l2 + amp1;
    let l4 = l3 + amp1;
    let l5 = l4 + amp1;

    let c = -99.1910;
    let d = -99.15;
    let amp2 = (d - c) / 3.0;
    let l6 = c + amp2;
    let l7 = l6 + amp2;
    let amp3 = (d - c) / 2.0;
    let l8 = c + amp3;

    [
        (min_long, l1, quarter_lat, max_lat),
        (l1, l2, quarter_lat, max_lat),
        (l2, l3, quarter_lat, max_lat),
        (l3, l4, quarter_lat, max_lat),
        (l4, l5, quarter_lat, max_lat),
        (l5, max_long, quarter_lat, max_lat),
        (c, l6, med_lat, quarter_lat),
        (l6, l7, med_lat, quarter_lat),
        (l7, d, med_lat, quarter_lat),
        (c, l8, b, med_lat),
        (l8, d, b, med_lat),
        (c, l8, a, b),
        (l8, d, a, b),
        (c, l8, min_lat, a),
        (l8, d, min_lat, a),
    ]
}

/// The paper calls two cells neighbours when they share a side or a part of one; touching at a corner does not count.
fn do_boxes_share_a_side(left: GridBox, right: GridBox) -> bool {
    let shared_longitude_span =
        left.0.max(left.1).min(right.0.max(right.1)) - left.0.min(left.1).max(right.0.min(right.1));
    let shared_latitude_span =
        left.2.max(left.3).min(right.2.max(right.3)) - left.2.min(left.3).max(right.2.min(right.3));
    let is_side_by_side = shared_longitude_span.abs() <= SHARED_SIDE_TOLERANCE_DEGREES
        && shared_latitude_span > SHARED_SIDE_TOLERANCE_DEGREES;
    let is_stacked = shared_latitude_span.abs() <= SHARED_SIDE_TOLERANCE_DEGREES
        && shared_longitude_span > SHARED_SIDE_TOLERANCE_DEGREES;
    is_side_by_side || is_stacked
}

/// Pairs of cells of the hand-made grid that share a side.
pub(super) fn neighbor_pairs_of_legacy_grid() -> Vec<(CellIndex, CellIndex)> {
    let boxes = legacy_grid_boxes();
    let mut neighbor_pairs = Vec::new();
    for (left_position, &left) in boxes.iter().enumerate() {
        for (right_position, &right) in boxes.iter().enumerate().skip(left_position + 1) {
            if do_boxes_share_a_side(left, right) {
                neighbor_pairs.push((CellIndex(left_position), CellIndex(right_position)));
            }
        }
    }
    neighbor_pairs
}

// Reason: numeric conversion at a bounded boundary (station counts, distances, SQLite integers) stays far below the lossy range.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss
)]
fn parameterized_grid(stations: &[Station], num_clusters: usize) -> Vec<Vec<StationIndex>> {
    assert!(num_clusters > 0, "the number of clusters must be positive");
    assert!(
        num_clusters <= stations.len(),
        "the number of clusters cannot exceed the number of stations"
    );

    let min_lat = stations
        .iter()
        .map(|station| station.lat)
        .fold(f64::INFINITY, f64::min);
    let max_lat = stations
        .iter()
        .map(|station| station.lat)
        .fold(f64::NEG_INFINITY, f64::max);
    let min_lon = stations
        .iter()
        .map(|station| station.lon)
        .fold(f64::INFINITY, f64::min);
    let max_lon = stations
        .iter()
        .map(|station| station.lon)
        .fold(f64::NEG_INFINITY, f64::max);

    let columns = (num_clusters as f64).sqrt().ceil() as usize;
    let rows = num_clusters.div_ceil(columns);
    let lat_span = (max_lat - min_lat).max(f64::EPSILON);
    let lon_span = (max_lon - min_lon).max(f64::EPSILON);
    let mut partitions = vec![Vec::new(); num_clusters];

    for station in stations {
        let column = (((station.lon - min_lon) / lon_span) * columns as f64)
            .floor()
            .min((columns - 1) as f64) as usize;
        let row = (((station.lat - min_lat) / lat_span) * rows as f64)
            .floor()
            .min((rows - 1) as f64) as usize;
        let cell = row * columns + column;
        let cluster = cell.min(num_clusters - 1);
        partitions[cluster].push(station.index);
    }

    for empty in 0..num_clusters {
        if partitions[empty].is_empty() {
            let donor = (0..num_clusters)
                .filter(|&candidate| partitions[candidate].len() > 1)
                .max_by_key(|&candidate| partitions[candidate].len())
                .expect("enough stations for every cluster");
            let station = partitions[donor].pop().expect("donor cluster is nonempty");
            partitions[empty].push(station);
        }
    }

    partitions
}
