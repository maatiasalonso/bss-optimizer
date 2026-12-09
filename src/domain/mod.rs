pub mod cells;
pub mod constraints;
pub mod district;
pub mod spatial;
pub mod station;
pub mod types;

pub use cells::{CellNeighborhood, CellNeighborhoodError};
pub use constraints::{
    find_constraint_violations, ConstraintCheckInput, ConstraintKind, ConstraintViolation,
    NO_DISTRICT_INDEX,
};
pub use district::{District, DistrictingSolution};
pub use spatial::{DistanceMatrix, PriorityBuckets, ReachabilityMap};
pub use station::Station;
pub use types::{CellIndex, Meters, NetFlow, PriorityTier, StationId, StationIndex};
