use super::types::{CellIndex, StationIndex};

/// Why a set of cells is not a partition of the stations with a valid list of neighbours.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CellNeighborhoodError {
    StationOutOfRange {
        station: StationIndex,
        num_stations: usize,
    },
    StationInManyCells {
        station: StationIndex,
    },
    StationInNoCell {
        station: StationIndex,
    },
    EmptyCell {
        cell: CellIndex,
    },
    NeighborCellOutOfRange {
        cell: CellIndex,
        cell_count: usize,
    },
}

impl std::fmt::Display for CellNeighborhoodError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::StationOutOfRange {
                station,
                num_stations,
            } => write!(
                f,
                "grid cells name station index {}, outside the {num_stations} stations of the instance",
                station.0
            ),
            Self::StationInManyCells { station } => write!(
                f,
                "grid cells put station index {} in more than one cell",
                station.0
            ),
            Self::StationInNoCell { station } => {
                write!(f, "grid cells leave station index {} in no cell", station.0)
            }
            Self::EmptyCell { cell } => {
                write!(f, "grid cell {} has no station to choose a hub from", cell.0)
            }
            Self::NeighborCellOutOfRange { cell, cell_count } => write!(
                f,
                "grid cell neighbours name cell {}, outside the {cell_count} cells of the grid",
                cell.0
            ),
        }
    }
}

impl std::error::Error for CellNeighborhoodError {}

/// The grid cells of the paper: a partition of the stations and, for each cell, the cells that share a side with it.
/// The paper allows a station to go only to a hub of its own cell or of a neighbouring cell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CellNeighborhood {
    cells: Vec<Vec<StationIndex>>,
    cell_of_station: Vec<CellIndex>,
    /// Row-major K by K flags; a cell counts as beside itself.
    same_or_neighbor_flags: Vec<bool>,
}

impl CellNeighborhood {
    /// # Errors
    /// When the cells are not a partition of `0..num_stations` into non-empty cells, or a neighbour pair names a cell that does not exist.
    pub fn new(
        cells: Vec<Vec<StationIndex>>,
        neighbor_pairs: &[(CellIndex, CellIndex)],
        num_stations: usize,
    ) -> Result<Self, CellNeighborhoodError> {
        let cell_count = cells.len();
        let mut assigned_cells: Vec<Option<CellIndex>> = vec![None; num_stations];
        for (cell_position, members) in cells.iter().enumerate() {
            let cell = CellIndex(cell_position);
            if members.is_empty() {
                return Err(CellNeighborhoodError::EmptyCell { cell });
            }
            for &station in members {
                let slot = assigned_cells.get_mut(station.0).ok_or(
                    CellNeighborhoodError::StationOutOfRange {
                        station,
                        num_stations,
                    },
                )?;
                if slot.is_some() {
                    return Err(CellNeighborhoodError::StationInManyCells { station });
                }
                *slot = Some(cell);
            }
        }
        let cell_of_station = assigned_cells
            .into_iter()
            .enumerate()
            .map(|(station_position, cell)| {
                cell.ok_or(CellNeighborhoodError::StationInNoCell {
                    station: StationIndex(station_position),
                })
            })
            .collect::<Result<Vec<CellIndex>, CellNeighborhoodError>>()?;

        let mut same_or_neighbor_flags = vec![false; cell_count * cell_count];
        for cell_position in 0..cell_count {
            same_or_neighbor_flags[cell_position * cell_count + cell_position] = true;
        }
        for &(left, right) in neighbor_pairs {
            for cell in [left, right] {
                if cell.0 >= cell_count {
                    return Err(CellNeighborhoodError::NeighborCellOutOfRange { cell, cell_count });
                }
            }
            same_or_neighbor_flags[left.0 * cell_count + right.0] = true;
            same_or_neighbor_flags[right.0 * cell_count + left.0] = true;
        }

        Ok(Self {
            cells,
            cell_of_station,
            same_or_neighbor_flags,
        })
    }

    #[must_use]
    pub fn cells(&self) -> &[Vec<StationIndex>] {
        &self.cells
    }

    /// None for a station index outside the instance.
    #[must_use]
    pub fn cell_of(&self, station: StationIndex) -> Option<CellIndex> {
        self.cell_of_station.get(station.0).copied()
    }

    #[must_use]
    pub fn are_same_or_neighbor_cells(&self, left: CellIndex, right: CellIndex) -> bool {
        let cell_count = self.cells.len();
        left.0 < cell_count
            && right.0 < cell_count
            && self.same_or_neighbor_flags[left.0 * cell_count + right.0]
    }

    /// The rule of the paper: a station may go to a hub of its own cell or of a cell beside it.
    #[must_use]
    pub fn is_allocation_allowed(&self, station: StationIndex, hub: StationIndex) -> bool {
        match (self.cell_of(station), self.cell_of(hub)) {
            (Some(station_cell), Some(hub_cell)) => {
                self.are_same_or_neighbor_cells(station_cell, hub_cell)
            }
            _ => false,
        }
    }

    /// Cells that share a side with `cell`, without the cell itself.
    #[must_use]
    pub fn neighbor_cells_of(&self, cell: CellIndex) -> Vec<CellIndex> {
        (0..self.cells.len())
            .map(CellIndex)
            .filter(|&other| other != cell && self.are_same_or_neighbor_cells(cell, other))
            .collect()
    }

    /// Stations of `cell` and of the cells beside it, in cell order: the pool a hub of that cell may be swapped with.
    #[must_use]
    pub fn stations_in_and_beside(&self, cell: CellIndex) -> Vec<StationIndex> {
        self.cells
            .iter()
            .enumerate()
            .filter(|(other_position, _)| {
                self.are_same_or_neighbor_cells(cell, CellIndex(*other_position))
            })
            .flat_map(|(_, members)| members.iter().copied())
            .collect()
    }
}
