use super::grid::{neighbor_pairs_of_legacy_grid, ManualGridClusterer, LEGACY_GRID_CELL_COUNT};
use crate::application::ports::{CellLayoutPort, SpatialClustererPort};
use crate::domain::{CellIndex, CellNeighborhood, CellNeighborhoodError, Station, StationIndex};

const PAPER_CELL_GRID_NAME: &str = "Grid cells of the paper";
/// The hand-made grid depends on coordinates alone, so the seed of the clustering port is not read.
const GRID_SEED_UNUSED: u64 = 0;
/// Stand-in edge beside an empty cell; such a grid is refused before any edge is compared.
const EDGE_BESIDE_EMPTY_CELL: f64 = 0.0;

/// The grid the neighbour-cell rule of the paper runs on. With 15 cells it is the hand-made grid of the case study.
/// The paper prints no grid for any other count, so those get rows of cells that hold about the same number of stations.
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
        if num_cells == LEGACY_GRID_CELL_COUNT {
            let cells = ManualGridClusterer.partition(stations, num_cells, GRID_SEED_UNUSED);
            return CellNeighborhood::new(cells, &neighbor_pairs_of_legacy_grid(), stations.len());
        }
        let (cells, neighbor_pairs) = build_balanced_rows(stations, num_cells);
        CellNeighborhood::new(cells, &neighbor_pairs, stations.len())
    }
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
fn build_balanced_rows(
    stations: &[Station],
    num_cells: usize,
) -> (Vec<Vec<StationIndex>>, Vec<(CellIndex, CellIndex)>) {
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
