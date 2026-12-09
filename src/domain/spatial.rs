use super::cells::CellNeighborhood;
use super::station::Station;
use super::types::{Meters, StationIndex};

/// Encapsulates the flat distance matrix between all stations in the network.
#[derive(Debug, Clone)]
pub struct DistanceMatrix {
    num_stations: usize,
    distances: Vec<u32>,
}

impl DistanceMatrix {
    #[must_use]
    pub fn new(num_stations: usize, distances: Vec<u32>) -> Self {
        assert_eq!(
            distances.len(),
            num_stations * num_stations,
            "Distance matrix dimension mismatch"
        );
        Self {
            num_stations,
            distances,
        }
    }

    #[inline]
    #[must_use]
    pub fn dist(&self, i: StationIndex, j: StationIndex) -> Meters {
        Meters(self.distances[i.0 * self.num_stations + j.0])
    }
}

/// Pairwise connectivity flags (the `acc` matrix of an instance file).
/// A pair with flag 0 is never reachable, even when it is within dmax.
#[derive(Debug, Clone)]
pub struct ConnectivityMatrix {
    num_stations: usize,
    is_connected_flags: Vec<bool>,
}

impl ConnectivityMatrix {
    #[must_use]
    pub fn new(num_stations: usize, is_connected_flags: Vec<bool>) -> Self {
        assert_eq!(
            is_connected_flags.len(),
            num_stations * num_stations,
            "Connectivity matrix dimension mismatch"
        );
        Self {
            num_stations,
            is_connected_flags,
        }
    }

    #[inline]
    #[must_use]
    pub fn is_connected(&self, i: StationIndex, j: StationIndex) -> bool {
        self.is_connected_flags[i.0 * self.num_stations + j.0]
    }

    /// Counts pairs within dmax that the connectivity matrix excludes.
    #[must_use]
    pub fn count_pairs_excluded_within_dmax(&self, matrix: &DistanceMatrix, dmax: Meters) -> usize {
        let mut excluded_count = 0;
        for i in 0..self.num_stations {
            for j in 0..self.num_stations {
                let (from, to) = (StationIndex(i), StationIndex(j));
                if matrix.dist(from, to) <= dmax && !self.is_connected(from, to) {
                    excluded_count += 1;
                }
            }
        }
        excluded_count
    }
}

/// Sparse Inverted Reachability Index.
/// For each station, pre-indexes only the stations within the maximum driving cutoff dmax.
/// This completely eliminates the need for dense nested loops during MIP model generation.
#[derive(Debug, Clone)]
pub struct ReachabilityMap {
    /// `stations_within_dmax`[i] = list of j where dist(i, j) <= dmax and acc(i, j) is 1
    neighbors_within_dmax: Vec<Vec<StationIndex>>,
}

impl ReachabilityMap {
    #[must_use]
    pub fn build(
        matrix: &DistanceMatrix,
        connectivity: &ConnectivityMatrix,
        num_stations: usize,
        dmax: Meters,
    ) -> Self {
        let mut neighbors = Vec::with_capacity(num_stations);
        for i in 0..num_stations {
            let mut reachable = Vec::new();
            for j in 0..num_stations {
                let (from, to) = (StationIndex(i), StationIndex(j));
                if matrix.dist(from, to) <= dmax && connectivity.is_connected(from, to) {
                    reachable.push(to);
                }
            }
            neighbors.push(reachable);
        }
        Self {
            neighbors_within_dmax: neighbors,
        }
    }

    /// The same map without the pairs the neighbour-cell rule of the paper forbids.
    #[must_use]
    pub fn restricted_to_neighbor_cells(&self, cells: &CellNeighborhood) -> Self {
        let neighbors_within_dmax = self
            .neighbors_within_dmax
            .iter()
            .enumerate()
            .map(|(center_position, reachable)| {
                let center = StationIndex(center_position);
                reachable
                    .iter()
                    .copied()
                    .filter(|&station| cells.is_allocation_allowed(station, center))
                    .collect()
            })
            .collect();
        Self {
            neighbors_within_dmax,
        }
    }

    /// Ordered (centre, station) pairs the map allows, a station with itself included.
    #[must_use]
    pub fn pair_count(&self) -> usize {
        self.neighbors_within_dmax.iter().map(Vec::len).sum()
    }

    /// Fast lookup: returns the list of stations reachable from center within dmax
    #[inline]
    #[must_use]
    pub fn reachable_from(&self, center: StationIndex) -> &[StationIndex] {
        &self.neighbors_within_dmax[center.0]
    }

    /// O(N) fast coverability check: verifies that every station can reach at least one of the selected hubs
    #[must_use]
    pub fn is_coverable(
        &self,
        _matrix: &DistanceMatrix,
        hubs: &[StationIndex],
        _dmax: Meters,
        num_stations: usize,
    ) -> bool {
        let mut covered = vec![false; num_stations];
        for &hub in hubs {
            for &station in self.reachable_from(hub) {
                covered[station.0] = true;
            }
        }
        covered.iter().all(|&is_covered| is_covered)
    }
}

/// Pre-grouped station indices bucketed by operational priority tier.
/// Allows O(1) retrieval of all Tier-1 stations rather than scanning the entire city.
#[derive(Debug, Clone)]
pub struct PriorityBuckets {
    pub tier_stations: [Vec<StationIndex>; 4],
}

impl PriorityBuckets {
    #[must_use]
    pub fn from_stations(stations: &[Station]) -> Self {
        let mut buckets = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
        for st in stations {
            let idx = st.priority.as_index();
            buckets[idx].push(st.index);
        }
        Self {
            tier_stations: buckets,
        }
    }

    #[inline]
    #[must_use]
    pub fn get_stations(&self, tier_idx: usize) -> &[StationIndex] {
        &self.tier_stations[tier_idx]
    }
}
