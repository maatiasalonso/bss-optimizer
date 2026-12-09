use crate::domain::{CellNeighborhood, CellNeighborhoodError, Station};

/// Port for a grid over the map: which cell each station is in, and which cells are neighbours.
pub trait CellLayoutPort: Send + Sync {
    fn layout_name(&self) -> &'static str;

    /// # Errors
    /// When the layout cannot put every station in exactly one non-empty cell.
    fn cell_neighborhood(
        &self,
        stations: &[Station],
        num_cells: usize,
    ) -> Result<CellNeighborhood, CellNeighborhoodError>;
}
