use super::cells::CellNeighborhood;
use super::district::DistrictingSolution;
use super::spatial::ReachabilityMap;
use super::station::Station;
use super::types::{PriorityTier, StationIndex};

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
    pub reachability: &'a ReachabilityMap,
    pub balance_ratio: f64,
    pub priority_tolerance: i32,
    pub num_clusters: usize,
    pub all_priorities: bool,
    /// Grid cells of the paper; `None` when the neighbour-cell rule is not in force.
    pub cell_neighborhood: Option<&'a CellNeighborhood>,
}

/// District index of a violation that belongs to no single district.
pub const NO_DISTRICT_INDEX: usize = usize::MAX;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ConstraintKind {
    Balance,
    Priority {
        tier: PriorityTier,
    },
    StationInNoDistrict {
        station: StationIndex,
    },
    StationInManyDistricts {
        station: StationIndex,
    },
    StationOutOfRange {
        station: StationIndex,
    },
    EmptyDistrict,
    DistrictCountMismatch,
    MemberUnreachableFromHub {
        member: StationIndex,
        hub: StationIndex,
    },
    HubNotInOwnZone {
        hub: StationIndex,
    },
    MemberOutsideNeighborCellsOfHub {
        member: StationIndex,
        hub: StationIndex,
    },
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
            ConstraintKind::StationInNoDistrict { station } => {
                write!(f, "station index {} belongs to no district", station.0)
            }
            ConstraintKind::StationInManyDistricts { station } => write!(
                f,
                "station index {} belongs to {} districts, first seen in district {}",
                station.0, self.measured_value, self.district_index
            ),
            ConstraintKind::StationOutOfRange { station } => write!(
                f,
                "district {}: station index {} is outside the {} stations of the instance",
                self.district_index, station.0, self.allowed_limit
            ),
            ConstraintKind::EmptyDistrict => {
                write!(f, "district {} has no member stations", self.district_index)
            }
            ConstraintKind::DistrictCountMismatch => write!(
                f,
                "solution has {} districts, expected K = {}",
                self.measured_value, self.allowed_limit
            ),
            ConstraintKind::MemberUnreachableFromHub { member, hub } => write!(
                f,
                "district {}: station index {} is not reachable from hub station index {} within dmax",
                self.district_index, member.0, hub.0
            ),
            ConstraintKind::HubNotInOwnZone { hub } => write!(
                f,
                "district {}: hub station index {} is not a member of its own zone",
                self.district_index, hub.0
            ),
            ConstraintKind::MemberOutsideNeighborCellsOfHub { member, hub } => write!(
                f,
                "district {}: station index {} is neither in the grid cell of hub station index {} nor in a cell beside it",
                self.district_index, member.0, hub.0
            ),
        }
    }
}

/// Independent of the solver: recomputes assignment, zone count, reach, alpha and beta from the districts alone.
#[must_use]
pub fn find_constraint_violations(input: &ConstraintCheckInput) -> Vec<ConstraintViolation> {
    let mut violations = Vec::new();
    check_zone_count(input, &mut violations);
    check_station_membership(input, &mut violations);
    let tiers: &[PriorityTier] = if input.all_priorities {
        &PRIORITY_TIERS_ALL
    } else {
        &PRIORITY_TIERS_FIRST_ONLY
    };
    let tier_targets = compute_tier_targets(input, tiers);

    for (district_index, district) in input.solution.districts.iter().enumerate() {
        let members: Vec<&Station> = district
            .member_stations
            .iter()
            .filter_map(|&member| input.stations.get(member.0))
            .collect();
        check_district_reach(input, district_index, &mut violations);
        check_district_cells(input, district_index, &mut violations);
        check_hub_is_member(input, district_index, &mut violations);
        check_district_balance(input, district_index, &members, &mut violations);
        if let Some(targets) = &tier_targets {
            check_district_priorities(
                input,
                district_index,
                &members,
                tiers,
                targets,
                &mut violations,
            );
        }
    }
    violations
}

fn check_zone_count(input: &ConstraintCheckInput, violations: &mut Vec<ConstraintViolation>) {
    let zone_count = input.solution.districts.len();
    if zone_count != input.num_clusters || input.num_clusters == 0 {
        violations.push(ConstraintViolation {
            district_index: NO_DISTRICT_INDEX,
            constraint: ConstraintKind::DistrictCountMismatch,
            measured_value: count_as_f64(zone_count),
            allowed_limit: count_as_f64(input.num_clusters),
        });
    }
}

/// Every station must sit in exactly one district; indices past the station list are reported, never indexed.
fn check_station_membership(
    input: &ConstraintCheckInput,
    violations: &mut Vec<ConstraintViolation>,
) {
    let mut membership_counts = vec![0usize; input.stations.len()];
    let mut first_district = vec![0usize; input.stations.len()];
    for (district_index, district) in input.solution.districts.iter().enumerate() {
        if district.member_stations.is_empty() {
            violations.push(ConstraintViolation {
                district_index,
                constraint: ConstraintKind::EmptyDistrict,
                measured_value: 0.0,
                allowed_limit: 1.0,
            });
        }
        for &member in &district.member_stations {
            if member.0 >= input.stations.len() {
                violations.push(out_of_range_violation(input, district_index, member));
                continue;
            }
            if membership_counts[member.0] == 0 {
                first_district[member.0] = district_index;
            }
            membership_counts[member.0] += 1;
        }
    }
    for (station_position, &count) in membership_counts.iter().enumerate() {
        let station = StationIndex(station_position);
        if count == 0 {
            violations.push(ConstraintViolation {
                district_index: NO_DISTRICT_INDEX,
                constraint: ConstraintKind::StationInNoDistrict { station },
                measured_value: 0.0,
                allowed_limit: 1.0,
            });
        } else if count > 1 {
            violations.push(ConstraintViolation {
                district_index: first_district[station_position],
                constraint: ConstraintKind::StationInManyDistricts { station },
                measured_value: count_as_f64(count),
                allowed_limit: 1.0,
            });
        }
    }
}

fn out_of_range_violation(
    input: &ConstraintCheckInput,
    district_index: usize,
    station: StationIndex,
) -> ConstraintViolation {
    ConstraintViolation {
        district_index,
        constraint: ConstraintKind::StationOutOfRange { station },
        measured_value: count_as_f64(station.0),
        allowed_limit: count_as_f64(input.stations.len()),
    }
}

fn check_district_reach(
    input: &ConstraintCheckInput,
    district_index: usize,
    violations: &mut Vec<ConstraintViolation>,
) {
    let district = &input.solution.districts[district_index];
    if district.hub_station.0 >= input.stations.len() {
        violations.push(out_of_range_violation(
            input,
            district_index,
            district.hub_station,
        ));
        return;
    }
    let mut is_reachable = vec![false; input.stations.len()];
    for &reachable in input.reachability.reachable_from(district.hub_station) {
        is_reachable[reachable.0] = true;
    }
    for &member in &district.member_stations {
        if member.0 < input.stations.len() && !is_reachable[member.0] {
            violations.push(ConstraintViolation {
                district_index,
                constraint: ConstraintKind::MemberUnreachableFromHub {
                    member,
                    hub: district.hub_station,
                },
                measured_value: count_as_f64(member.0),
                allowed_limit: count_as_f64(district.hub_station.0),
            });
        }
    }
}

/// Only under the neighbour-cell rule. Out-of-range stations are already reported by the membership and reach checks.
fn check_district_cells(
    input: &ConstraintCheckInput,
    district_index: usize,
    violations: &mut Vec<ConstraintViolation>,
) {
    let Some(cells) = input.cell_neighborhood else {
        return;
    };
    let district = &input.solution.districts[district_index];
    let hub = district.hub_station;
    if hub.0 >= input.stations.len() {
        return;
    }
    for &member in &district.member_stations {
        if member.0 < input.stations.len() && !cells.is_allocation_allowed(member, hub) {
            violations.push(ConstraintViolation {
                district_index,
                constraint: ConstraintKind::MemberOutsideNeighborCellsOfHub { member, hub },
                measured_value: count_as_f64(member.0),
                allowed_limit: count_as_f64(hub.0),
            });
        }
    }
}

/// Out-of-range hubs are already reported by the reach check, so they are skipped here.
fn check_hub_is_member(
    input: &ConstraintCheckInput,
    district_index: usize,
    violations: &mut Vec<ConstraintViolation>,
) {
    let district = &input.solution.districts[district_index];
    let hub = district.hub_station;
    if hub.0 < input.stations.len() && !district.member_stations.contains(&hub) {
        violations.push(ConstraintViolation {
            district_index,
            constraint: ConstraintKind::HubNotInOwnZone { hub },
            measured_value: count_as_f64(hub.0),
            allowed_limit: count_as_f64(district_index),
        });
    }
}

fn check_district_balance(
    input: &ConstraintCheckInput,
    district_index: usize,
    members: &[&Station],
    violations: &mut Vec<ConstraintViolation>,
) {
    let (sum_plus, sum_minus) = members.iter().fold((0i64, 0i64), |(plus, minus), s| {
        (plus + i64::from(s.r_plus), minus + i64::from(s.r_minus))
    });
    let activity = sum_plus + sum_minus;
    let balance_ratio = if activity == 0 {
        0.0
    } else {
        count_as_f64_signed((sum_plus - sum_minus).abs()) / count_as_f64_signed(activity)
    };
    // Negated so a NaN limit counts as violated instead of silently passing.
    let is_within_limit = balance_ratio <= input.balance_ratio + BALANCE_RATIO_TOLERANCE;
    if !is_within_limit {
        violations.push(ConstraintViolation {
            district_index,
            constraint: ConstraintKind::Balance,
            measured_value: balance_ratio,
            allowed_limit: input.balance_ratio,
        });
    }
}

/// None when K is 0: there is no per-district target to compare against.
fn compute_tier_targets(input: &ConstraintCheckInput, tiers: &[PriorityTier]) -> Option<Vec<i64>> {
    if input.num_clusters == 0 {
        return None;
    }
    Some(
        tiers
            .iter()
            .map(|&tier| {
                let tier_total = input.stations.iter().filter(|s| s.priority == tier).count();
                i64::try_from(tier_total / input.num_clusters).unwrap_or(i64::MAX)
            })
            .collect(),
    )
}

fn check_district_priorities(
    input: &ConstraintCheckInput,
    district_index: usize,
    members: &[&Station],
    tiers: &[PriorityTier],
    targets: &[i64],
    violations: &mut Vec<ConstraintViolation>,
) {
    for (&tier, &target) in tiers.iter().zip(targets) {
        let tier_count = i64::try_from(members.iter().filter(|s| s.priority == tier).count())
            .unwrap_or(i64::MAX);
        let deviation = (tier_count - target).abs();
        if deviation > i64::from(input.priority_tolerance) {
            violations.push(ConstraintViolation {
                district_index,
                constraint: ConstraintKind::Priority { tier },
                measured_value: count_as_f64_signed(deviation),
                allowed_limit: f64::from(input.priority_tolerance),
            });
        }
    }
}

// Reason: counts and flows are far below 2^52, so the conversion is exact.
#[allow(clippy::cast_precision_loss)]
fn count_as_f64(count: usize) -> f64 {
    count as f64
}

// Reason: flow sums are far below 2^52, so the conversion is exact.
#[allow(clippy::cast_precision_loss)]
fn count_as_f64_signed(value: i64) -> f64 {
    value as f64
}
