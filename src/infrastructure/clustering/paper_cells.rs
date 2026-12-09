use super::grid::{case_study_grid_lines, CaseStudyGridLines};
use crate::application::ports::CellLayoutPort;
use crate::domain::{CellIndex, CellNeighborhood, CellNeighborhoodError, Station, StationIndex};

const PAPER_CELL_GRID_NAME: &str = "Grid cells of the paper";
/// Stand-in edge beside an empty cell; such a grid is refused before any edge is compared.
const EDGE_BESIDE_EMPTY_CELL: f64 = 0.0;

/// Neighbour tables of the original 2020 implementation, as pairs of cell positions (its zone numbers minus one).
/// They are written out, not derived from the boxes: in the block of two-cell rows the original also pairs the cells
/// that touch only at a corner (9 and 12, 10 and 11, 11 and 14, 12 and 13).
const WHOLE_CASE_STUDY_NEIGHBOR_PAIRS: [(usize, usize); 28] = [
    (0, 1),
    (1, 2),
    (1, 6),
    (2, 3),
    (2, 6),
    (2, 7),
    (3, 4),
    (3, 7),
    (3, 8),
    (4, 5),
    (4, 8),
    (6, 7),
    (6, 9),
    (7, 8),
    (7, 9),
    (7, 10),
    (8, 10),
    (9, 10),
    (9, 11),
    (9, 12),
    (10, 11),
    (10, 12),
    (11, 12),
    (11, 13),
    (11, 14),
    (12, 13),
    (12, 14),
    (13, 14),
];
const WEST_HALF_NEIGHBOR_PAIRS: [(usize, usize); 9] = [
    (0, 1),
    (0, 2),
    (1, 2),
    (1, 3),
    (2, 3),
    (2, 4),
    (3, 4),
    (4, 5),
    (5, 6),
];
const EAST_HALF_NEIGHBOR_PAIRS: [(usize, usize); 7] =
    [(0, 1), (0, 3), (1, 2), (1, 3), (3, 4), (4, 5), (5, 6)];

/// The grid the neighbour-cell rule of the paper runs on. The three instances of the case study get the hand-made grids
/// of the original 2020 implementation: 15 cells for the whole system, 7 for its west half and 7 for its east half. Any
/// other set of stations gets rows of cells that hold about the same number of stations.
#[derive(Debug, Clone, Copy, Default)]
pub struct PaperCellGrid;

impl CellLayoutPort for PaperCellGrid {
    fn layout_name(&self) -> &'static str {
        PAPER_CELL_GRID_NAME
    }

    fn cell_neighborhood(
        &self,
        stations: &[Station],
        num_cells: usize,
    ) -> Result<CellNeighborhood, CellNeighborhoodError> {
        let (cells, neighbor_pairs) = lay_case_study_cells(stations, num_cells)
            .unwrap_or_else(|| build_balanced_rows(stations, num_cells));
        CellNeighborhood::new(cells, &neighbor_pairs, stations.len())
    }
}

/// The stations of each cell, and the pairs of cells that are neighbours.
type LaidCells = (Vec<Vec<StationIndex>>, Vec<(CellIndex, CellIndex)>);

/// One cell of a hand-made grid, in degrees.
#[derive(Debug, Clone, Copy)]
struct CellBox {
    west_lon: f64,
    east_lon: f64,
    south_lat: f64,
    north_lat: f64,
}

impl CellBox {
    /// The membership test of the original implementation: the west and north edges are outside the box, the east and
    /// south edges inside, so two boxes side by side never hold the same station.
    fn holds(&self, station: &Station) -> bool {
        station.lon > self.west_lon
            && station.lon <= self.east_lon
            && station.lat >= self.south_lat
            && station.lat < self.north_lat
    }
}

/// A hand-made grid of the case study: its boxes, and which of them the original implementation calls neighbours.
#[derive(Debug, Clone)]
struct CaseStudyLayout {
    boxes: Vec<CellBox>,
    neighbor_pairs: &'static [(usize, usize)],
}

impl CaseStudyLayout {
    /// The cells of the stations, or nothing when a station is in no box or a box stays empty: then this grid was not
    /// made for these stations.
    fn cells_of(&self, stations: &[Station]) -> Option<Vec<Vec<StationIndex>>> {
        let mut cells: Vec<Vec<StationIndex>> = vec![Vec::new(); self.boxes.len()];
        for station in stations {
            let cell_position = self
                .boxes
                .iter()
                .position(|cell_box| cell_box.holds(station))?;
            cells[cell_position].push(station.index);
        }
        cells.iter().all(|cell| !cell.is_empty()).then_some(cells)
    }

    fn neighbor_cell_pairs(&self) -> Vec<(CellIndex, CellIndex)> {
        self.neighbor_pairs
            .iter()
            .map(|&(left, right)| (CellIndex(left), CellIndex(right)))
            .collect()
    }
}

/// One row of boxes side by side, cut at the given longitudes from west to east.
fn row_of_boxes(edge_lons: &[f64], south_lat: f64, north_lat: f64) -> Vec<CellBox> {
    edge_lons
        .windows(2)
        .map(|edges| CellBox {
            west_lon: edges[0],
            east_lon: edges[1],
            south_lat,
            north_lat,
        })
        .collect()
}

/// A grid from the north row down: the north row, the middle row, then the three rows of the block below it, each cut
/// at the longitudes given for that part.
fn stack_rows(
    lines: &CaseStudyGridLines,
    north_row_lons: &[f64],
    middle_row_lons: &[f64],
    lower_block_lons: &[f64],
) -> Vec<CellBox> {
    let [first_cut_lat, second_cut_lat] = lines.lower_block_cut_lats;
    let mut boxes = row_of_boxes(north_row_lons, lines.north_row_south_lat, lines.north_lat);
    boxes.extend(row_of_boxes(
        middle_row_lons,
        lines.middle_row_south_lat,
        lines.north_row_south_lat,
    ));
    for (south_lat, north_lat) in [
        (second_cut_lat, lines.middle_row_south_lat),
        (first_cut_lat, second_cut_lat),
        (lines.south_lat, first_cut_lat),
    ] {
        boxes.extend(row_of_boxes(lower_block_lons, south_lat, north_lat));
    }
    boxes
}

/// The grids of the original implementation: the whole system, then its west half and its east half.
fn case_study_layouts() -> [CaseStudyLayout; 3] {
    let lines = case_study_grid_lines();
    let north = lines.north_row_lons;
    let middle = lines.middle_row_lons;
    let (block_west, block_east) = (middle[0], middle[3]);
    [
        CaseStudyLayout {
            boxes: stack_rows(
                &lines,
                &north,
                &middle,
                &[block_west, lines.lower_block_split_lon, block_east],
            ),
            neighbor_pairs: &WHOLE_CASE_STUDY_NEIGHBOR_PAIRS,
        },
        CaseStudyLayout {
            boxes: stack_rows(
                &lines,
                &[north[0], north[2], north[4]],
                &[middle[0], middle[1], middle[2]],
                &[block_west, block_east],
            ),
            neighbor_pairs: &WEST_HALF_NEIGHBOR_PAIRS,
        },
        CaseStudyLayout {
            boxes: stack_rows(
                &lines,
                &[north[3], north[4], north[5], north[6]],
                &[middle[1], block_east],
                &[middle[1], block_east],
            ),
            neighbor_pairs: &EAST_HALF_NEIGHBOR_PAIRS,
        },
    ]
}

/// The first hand-made grid with this many cells that holds every station, if there is one.
fn lay_case_study_cells(stations: &[Station], num_cells: usize) -> Option<LaidCells> {
    case_study_layouts()
        .into_iter()
        .filter(|layout| layout.boxes.len() == num_cells)
        .find_map(|layout| {
            layout
                .cells_of(stations)
                .map(|cells| (cells, layout.neighbor_cell_pairs()))
        })
}

/// One cell of a finished row: where it starts and ends in longitude; the outer cells of a row have no outer edge.
#[derive(Debug, Clone, Copy)]
struct RowCell {
    cell: CellIndex,
    west_edge: f64,
    east_edge: f64,
}

/// The row count closest to a square grid.
fn row_count_for(num_cells: usize) -> usize {
    (1..=num_cells)
        .min_by_key(|row_count| (row_count * row_count).abs_diff(num_cells))
        .unwrap_or(0)
}

/// Cuts `sorted` into one chunk per weight, sized in proportion; with at least as many items as the weights add up to,
/// no chunk is empty.
fn split_by_weights<'a>(sorted: &[&'a Station], weights: &[usize]) -> Vec<Vec<&'a Station>> {
    let total_weight: usize = weights.iter().sum();
    let mut chunks = Vec::with_capacity(weights.len());
    let mut cumulative_weight = 0;
    let mut start = 0;
    for &weight in weights {
        cumulative_weight += weight;
        let end = sorted.len() * cumulative_weight / total_weight.max(1);
        chunks.push(sorted[start..end].to_vec());
        start = end;
    }
    chunks
}

fn edge_between(west_chunk: &[&Station], east_chunk: &[&Station]) -> f64 {
    match (west_chunk.last(), east_chunk.first()) {
        (Some(west_station), Some(east_station)) => {
            f64::midpoint(west_station.lon, east_station.lon)
        }
        _ => EDGE_BESIDE_EMPTY_CELL,
    }
}

/// Rows from south to north, each cut from west to east. Two cells are neighbours when they are consecutive in a row, or
/// sit in consecutive rows and their longitude ranges overlap: a shared side or a part of one, as the paper defines it.
fn build_balanced_rows(stations: &[Station], num_cells: usize) -> LaidCells {
    let mut cells: Vec<Vec<StationIndex>> = Vec::with_capacity(num_cells);
    let mut neighbor_pairs = Vec::new();
    let row_count = row_count_for(num_cells);
    if row_count == 0 {
        return (cells, neighbor_pairs);
    }
    let cells_per_row: Vec<usize> = (0..row_count)
        .map(|row| num_cells / row_count + usize::from(row < num_cells % row_count))
        .collect();

    let mut south_to_north: Vec<&Station> = stations.iter().collect();
    south_to_north.sort_by(|left, right| {
        left.lat
            .total_cmp(&right.lat)
            .then(left.lon.total_cmp(&right.lon))
            .then(left.index.cmp(&right.index))
    });

    let mut row_to_the_south: Vec<RowCell> = Vec::new();
    for (mut west_to_east, &cells_in_row) in split_by_weights(&south_to_north, &cells_per_row)
        .into_iter()
        .zip(&cells_per_row)
    {
        west_to_east.sort_by(|left, right| {
            left.lon
                .total_cmp(&right.lon)
                .then(left.lat.total_cmp(&right.lat))
                .then(left.index.cmp(&right.index))
        });
        let chunks = split_by_weights(&west_to_east, &vec![1; cells_in_row]);
        let mut current_row: Vec<RowCell> = Vec::with_capacity(chunks.len());
        for (position, chunk) in chunks.iter().enumerate() {
            let row_cell = RowCell {
                cell: CellIndex(cells.len()),
                west_edge: if position == 0 {
                    f64::NEG_INFINITY
                } else {
                    edge_between(&chunks[position - 1], chunk)
                },
                east_edge: chunks
                    .get(position + 1)
                    .map_or(f64::INFINITY, |next| edge_between(chunk, next)),
            };
            if let Some(west_neighbor) = current_row.last() {
                neighbor_pairs.push((west_neighbor.cell, row_cell.cell));
            }
            for south_cell in &row_to_the_south {
                let shared_span = row_cell.east_edge.min(south_cell.east_edge)
                    - row_cell.west_edge.max(south_cell.west_edge);
                if shared_span > 0.0 {
                    neighbor_pairs.push((south_cell.cell, row_cell.cell));
                }
            }
            current_row.push(row_cell);
            cells.push(chunk.iter().map(|station| station.index).collect());
        }
        row_to_the_south = current_row;
    }
    (cells, neighbor_pairs)
}
