use crate::application::ports::SpatialClustererPort;
use crate::domain::{Station, StationIndex};

/// The hand-made grid exists for this cell count only; any other count gets rows and columns over the bounding box.
const LEGACY_GRID_CELL_COUNT: usize = 15;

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

/// Edges of the hand-made grids of the case study, in degrees, with the values of the original 2020 implementation.
#[derive(Debug, Clone, Copy)]
pub(super) struct CaseStudyGridLines {
    pub south_lat: f64,
    pub north_lat: f64,
    /// South edge of the north row and north edge of the middle row.
    pub north_row_south_lat: f64,
    /// South edge of the middle row and north edge of the block below it.
    pub middle_row_south_lat: f64,
    /// The two latitudes that cut the block below the middle row into three rows, south first.
    pub lower_block_cut_lats: [f64; 2],
    /// Edges of the six cells of the north row, west to east.
    pub north_row_lons: [f64; 7],
    /// Edges of the three cells of the middle row, west to east. Its outer edges also bound the block below it.
    pub middle_row_lons: [f64; 4],
    /// Longitude that cuts each row of the block below the middle row in two.
    pub lower_block_split_lon: f64,
}

pub(super) fn case_study_grid_lines() -> CaseStudyGridLines {
    let south_lat = 19.3582;
    let north_lat = 19.444_033;
    let middle_row_south_lat = f64::midpoint(north_lat, south_lat);
    let lower_row_height = (middle_row_south_lat - south_lat) / 3.0;
    let first_cut_lat = south_lat + lower_row_height;
    let second_cut_lat = first_cut_lat + lower_row_height;

    let north_row_west_lon = -99.20781;
    let north_row_east_lon = -99.13;
    let north_cell_width = (north_row_east_lon - north_row_west_lon) / 6.0;
    let mut north_row_lons = [north_row_west_lon; 7];
    for position in 1..6 {
        north_row_lons[position] = north_row_lons[position - 1] + north_cell_width;
    }
    north_row_lons[6] = north_row_east_lon;

    let lower_block_west_lon = -99.1910;
    let lower_block_east_lon = -99.15;
    let middle_cell_width = (lower_block_east_lon - lower_block_west_lon) / 3.0;
    let middle_first_cut_lon = lower_block_west_lon + middle_cell_width;

    CaseStudyGridLines {
        south_lat,
        north_lat,
        north_row_south_lat: 19.42,
        middle_row_south_lat,
        lower_block_cut_lats: [first_cut_lat, second_cut_lat],
        north_row_lons,
        middle_row_lons: [
            lower_block_west_lon,
            middle_first_cut_lon,
            middle_first_cut_lon + middle_cell_width,
            lower_block_east_lon,
        ],
        lower_block_split_lon: lower_block_west_lon
            + (lower_block_east_lon - lower_block_west_lon) / 2.0,
    }
}

fn legacy_grid_boxes() -> [GridBox; LEGACY_GRID_CELL_COUNT] {
    let lines = case_study_grid_lines();
    let north = lines.north_row_lons;
    let [block_west, middle_first_cut, middle_second_cut, block_east] = lines.middle_row_lons;
    let block_split = lines.lower_block_split_lon;
    let [first_cut_lat, second_cut_lat] = lines.lower_block_cut_lats;
    let (north_row_south, middle_row_south) =
        (lines.north_row_south_lat, lines.middle_row_south_lat);

    [
        (north[0], north[1], north_row_south, lines.north_lat),
        (north[1], north[2], north_row_south, lines.north_lat),
        (north[2], north[3], north_row_south, lines.north_lat),
        (north[3], north[4], north_row_south, lines.north_lat),
        (north[4], north[5], north_row_south, lines.north_lat),
        (north[5], north[6], north_row_south, lines.north_lat),
        (
            block_west,
            middle_first_cut,
            middle_row_south,
            north_row_south,
        ),
        (
            middle_first_cut,
            middle_second_cut,
            middle_row_south,
            north_row_south,
        ),
        (
            middle_second_cut,
            block_east,
            middle_row_south,
            north_row_south,
        ),
        (block_west, block_split, second_cut_lat, middle_row_south),
        (block_split, block_east, second_cut_lat, middle_row_south),
        (block_west, block_split, first_cut_lat, second_cut_lat),
        (block_split, block_east, first_cut_lat, second_cut_lat),
        (block_west, block_split, lines.south_lat, first_cut_lat),
        (block_split, block_east, lines.south_lat, first_cut_lat),
    ]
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
