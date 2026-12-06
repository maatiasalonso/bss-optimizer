use super::district::DistrictingSolution;
use super::station::Station;
use super::types::PriorityTier;

/// Slack matching the solver's feasibility tolerance, so a solution the
/// model accepts is not reported as a violation over floating-point noise.
const BALANCE_RATIO_TOLERANCE: f64 = 1e-6;

const PRIORITY_TIERS_ALL: [PriorityTier; 4] = [
    PriorityTier::Tier1,
    PriorityTier::Tier2,
    PriorityTier::Tier3,
    PriorityTier::Tier4,
];
const PRIORITY_TIERS_FIRST_ONLY: [PriorityTier; 1] = [PriorityTier::Tier1];

#[derive(Debug, Clone, Copy)]
pub struct ConstraintCheckInput<'a> {
    pub solution: &'a DistrictingSolution,
    pub stations: &'a [Station],
    pub balance_ratio: f64,
    pub priority_tolerance: i32,
    pub num_clusters: usize,
    pub all_priorities: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ConstraintKind {
    Balance,
    Priority { tier: PriorityTier },
}

#[derive(Debug, Clone, PartialEq)]
pub struct ConstraintViolation {
    pub district_index: usize,
    pub constraint: ConstraintKind,
    pub measured_value: f64,
    pub allowed_limit: f64,
}

impl std::fmt::Display for ConstraintViolation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.constraint {
            ConstraintKind::Balance => write!(
                f,
                "district {}: alpha balance ratio {:.6} exceeds limit {}",
                self.district_index, self.measured_value, self.allowed_limit
            ),
            ConstraintKind::Priority { tier } => write!(
                f,
                "district {}: beta deviation {} for {:?} exceeds limit {}",
                self.district_index, self.measured_value, tier, self.allowed_limit
            ),
        }
    }
}

/// Independent of the solver: recomputes alpha and beta from the assignment alone.
#[must_use]
// Reason: numeric conversion at a bounded boundary (station counts, distances, SQLite integers) stays far below the lossy range.
#[allow(clippy::cast_possible_wrap, clippy::cast_precision_loss)]
pub fn find_constraint_violations(input: &ConstraintCheckInput) -> Vec<ConstraintViolation> {
    let mut violations = Vec::new();
    let tiers: &[PriorityTier] = if input.all_priorities {
        &PRIORITY_TIERS_ALL
    } else {
        &PRIORITY_TIERS_FIRST_ONLY
    };
    let tier_targets: Vec<i64> = tiers
        .iter()
        .map(|&tier| {
            let tier_total = input.stations.iter().filter(|s| s.priority == tier).count();
            (tier_total / input.num_clusters.max(1)) as i64
        })
        .collect();

    for (district_index, district) in input.solution.districts.iter().enumerate() {
        let (sum_plus, sum_minus) = district
            .member_stations
            .iter()
            .map(|&member| &input.stations[member.0])
            .fold((0i64, 0i64), |(plus, minus), s| {
                (plus + i64::from(s.r_plus), minus + i64::from(s.r_minus))
            });
        let activity = sum_plus + sum_minus;
        let balance_ratio = if activity == 0 {
            0.0
        } else {
            (sum_plus - sum_minus).abs() as f64 / activity as f64
        };
        if balance_ratio > input.balance_ratio + BALANCE_RATIO_TOLERANCE {
            violations.push(ConstraintViolation {
                district_index,
                constraint: ConstraintKind::Balance,
                measured_value: balance_ratio,
                allowed_limit: input.balance_ratio,
            });
        }

        for (&tier, &target) in tiers.iter().zip(&tier_targets) {
            let tier_count = district
                .member_stations
                .iter()
                .filter(|&&member| input.stations[member.0].priority == tier)
                .count() as i64;
            let deviation = (tier_count - target).abs();
            if deviation > i64::from(input.priority_tolerance) {
                violations.push(ConstraintViolation {
                    district_index,
                    constraint: ConstraintKind::Priority { tier },
                    measured_value: deviation as f64,
                    allowed_limit: f64::from(input.priority_tolerance),
                });
            }
        }
    }
    violations
}
