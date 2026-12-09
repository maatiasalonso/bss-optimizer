use super::optimize::{OptimizationConfig, OptimizeDistrictingUseCase, OptimizeError};
use crate::application::ports::{AssignmentSolverPort, SpatialClustererPort};
use crate::domain::{ConstraintViolation, DistanceMatrix, Meters, ReachabilityMap, Station};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq)]
pub enum BenchmarkError {
    Optimize(OptimizeError),
    ConstraintViolations {
        violations: Vec<ConstraintViolation>,
    },
}

impl std::fmt::Display for BenchmarkError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Optimize(error) => write!(f, "{error}"),
            Self::ConstraintViolations { violations } => {
                write!(f, "Constraint check: {} violation(s)", violations.len())
            }
        }
    }
}

impl std::error::Error for BenchmarkError {}

impl From<OptimizeError> for BenchmarkError {
    fn from(error: OptimizeError) -> Self {
        Self::Optimize(error)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BenchmarkRow {
    pub algorithm_name: String,
    pub best_distance_m: u32,
    pub avg_distance_m: f64,
    pub avg_radius_m: f64,
    pub avg_runtime_s: f64,
    /// Assignment models that stopped at the solver time limit, summed over the runs.
    #[serde(default)]
    pub time_limited_solves: usize,
}

#[derive(Debug, Clone, Copy)]
pub struct BenchmarkConfig {
    pub balance: f64,
    pub priority: i32,
    pub allprior: bool,
}

pub struct BenchmarkUseCase<'a> {
    stations: &'a [Station],
    distances: &'a DistanceMatrix,
    reachability: &'a ReachabilityMap,
    dmax: Meters,
    num_clusters: usize,
    solver: &'a dyn AssignmentSolverPort,
    config: BenchmarkConfig,
}

impl std::fmt::Debug for BenchmarkUseCase<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BenchmarkUseCase")
            .field("stations_count", &self.stations.len())
            .field("dmax", &self.dmax)
            .field("num_clusters", &self.num_clusters)
            .finish()
    }
}

impl<'a> BenchmarkUseCase<'a> {
    pub fn new(
        stations: &'a [Station],
        distances: &'a DistanceMatrix,
        reachability: &'a ReachabilityMap,
        dmax: Meters,
        num_clusters: usize,
        solver: &'a dyn AssignmentSolverPort,
        config: BenchmarkConfig,
    ) -> Self {
        Self {
            stations,
            distances,
            reachability,
            dmax,
            num_clusters,
            solver,
            config,
        }
    }

    // Reason: numeric conversion at a bounded boundary (station counts, distances, SQLite integers) stays far below the lossy range.
    #[allow(clippy::cast_precision_loss)]
    pub fn execute(
        &self,
        clusterers: &[&dyn SpatialClustererPort],
        runs_per_clusterer: usize,
        iterations_per_run: usize,
    ) -> Result<Vec<BenchmarkRow>, BenchmarkError> {
        let mut results = Vec::new();

        for &clusterer in clusterers {
            let mut best_scores = Vec::new();
            let mut avg_radii = Vec::new();
            let mut runtimes = Vec::new();
            let mut time_limited_solves = 0;

            for r in 0..runs_per_clusterer {
                let seed = 42 + (r as u64 * 100);
                let partitions = clusterer.partition(self.stations, self.num_clusters, seed);

                let config = OptimizationConfig {
                    max_iterations: iterations_per_run,
                    max_stale_iterations: None,
                    neighborhood_structure: vec![1, 2, 3],
                    neighborhood_size: 3,
                    balance: self.config.balance,
                    priority: self.config.priority,
                    allprior: self.config.allprior,
                    seed,
                };

                let use_case = OptimizeDistrictingUseCase::new(
                    self.stations,
                    self.distances,
                    self.reachability,
                    self.dmax,
                    &partitions,
                    self.solver,
                    config,
                );

                let out = use_case.execute(|_, _, _, _| {})?;
                if !out.constraint_violations.is_empty() {
                    return Err(BenchmarkError::ConstraintViolations {
                        violations: out.constraint_violations,
                    });
                }
                best_scores.push(out.solution.total_distance.0);
                avg_radii.push(out.solution.avg_radius);
                runtimes.push(out.runtime_ms as f64 / 1000.0);
                time_limited_solves += out.time_limited_solves;
            }

            let min_dist = *best_scores.iter().min().unwrap_or(&0);
            let avg_dist = f64::from(best_scores.iter().sum::<u32>()) / best_scores.len() as f64;
            let avg_radius = avg_radii.iter().sum::<f64>() / avg_radii.len() as f64;
            let avg_runtime = runtimes.iter().sum::<f64>() / runtimes.len() as f64;

            results.push(BenchmarkRow {
                algorithm_name: clusterer.algorithm_name().to_string(),
                best_distance_m: min_dist,
                avg_distance_m: avg_dist,
                avg_radius_m: avg_radius,
                avg_runtime_s: avg_runtime,
                time_limited_solves,
            });
        }

        Ok(results)
    }
}
