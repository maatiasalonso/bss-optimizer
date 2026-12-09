use crate::domain::spatial::ConnectivityMatrix;
use crate::domain::{
    DistanceMatrix, Meters, PriorityBuckets, PriorityTier, ReachabilityMap, Station, StationId,
    StationIndex,
};
use std::collections::HashMap;
use std::error::Error;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::str::FromStr;

/// Bounds keep the N x N allocations of an untrusted file small (2,000^2 u32 = 16 MB).
pub const MAX_STATIONS: usize = 2_000;
pub const MAX_DISTRICTS: usize = 200;

const FIELD_STATIONS: &str = "ESTACIONES";
const FIELD_NET_FLOW_PLUS: &str = "r_mas";
const FIELD_NET_FLOW_MINUS: &str = "r_menos";
const FIELD_DISTRICTS: &str = "cl";
const FIELD_DMAX: &str = "dmax";
const FIELD_BALANCE: &str = "balance";
const FIELD_PRIORITY_TOLERANCE: &str = "prioridad";
const FIELD_ALL_PRIORITIES: &str = "restrc_allprior";
const FIELD_DISTANCES: &str = "dist";
const FIELD_CONNECTIVITY: &str = "acc";
const FIELD_PRIORITY_ROWS: &str = "prior";
const FIELD_LATITUDE: &str = "latitude";
const FIELD_LONGITUDE: &str = "longitude";
const FIELD_STATION_ID: &str = "station id";
const PRIORITY_TIER_COUNT: usize = 4;
const DEFAULT_TIER_VALUE: u8 = 4;

/// Typed failure of instance loading; every variant names the file and the field.
#[derive(Debug)]
pub enum DataLoadError {
    Io {
        file: PathBuf,
        source: std::io::Error,
    },
    MissingFileStem {
        file: PathBuf,
    },
    MissingField {
        file: PathBuf,
        field: String,
    },
    InvalidNumber {
        file: PathBuf,
        field: String,
        value: String,
    },
    CountOutOfRange {
        file: PathBuf,
        field: String,
        value: usize,
        limit: usize,
    },
    MatrixShape {
        file: PathBuf,
        field: String,
        expected: usize,
        found: usize,
        axis: &'static str,
    },
    ConnectivityNotBinary {
        file: PathBuf,
        row: usize,
        column: usize,
        value: i32,
    },
    MissingCoordinates {
        file: PathBuf,
        station_id: usize,
    },
}

impl fmt::Display for DataLoadError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { file, source } => {
                write!(formatter, "cannot read instance file {}: {source}", file.display())
            }
            Self::MissingFileStem { file } => {
                write!(formatter, "instance file {} has no file stem to use as its name", file.display())
            }
            Self::MissingField { file, field } => {
                write!(formatter, "instance file {} is missing field '{field}'", file.display())
            }
            Self::InvalidNumber { file, field, value } => write!(
                formatter,
                "instance file {} field '{field}' has a value that is not a valid number: '{value}'",
                file.display()
            ),
            Self::CountOutOfRange { file, field, value, limit } => write!(
                formatter,
                "instance file {} field '{field}' has count {value}, allowed range is 1..={limit}",
                file.display()
            ),
            Self::MatrixShape { file, field, expected, found, axis } => write!(
                formatter,
                "instance file {} field '{field}' has {found} {axis}, expected {expected}",
                file.display()
            ),
            Self::ConnectivityNotBinary { file, row, column, value } => write!(
                formatter,
                "instance file {} field '{FIELD_CONNECTIVITY}' row {row} column {column} is {value}, expected 0 or 1",
                file.display()
            ),
            Self::MissingCoordinates { file, station_id } => write!(
                formatter,
                "geodata file {} has no coordinates for station id {station_id}",
                file.display()
            ),
        }
    }
}

impl Error for DataLoadError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ParsedInstance {
    pub name: String,
    pub num_stations: usize,
    pub num_clusters: usize,
    pub stations: Vec<Station>,
    pub distances: DistanceMatrix,
    pub connectivity: ConnectivityMatrix,
    pub reachability: ReachabilityMap,
    pub priority_buckets: PriorityBuckets,
    pub dmax: Meters,
    pub default_balance: f64,
    pub default_priority: i32,
    pub default_allprior: bool,
}

fn parse_number<T: FromStr>(file: &Path, field: &str, text: &str) -> Result<T, DataLoadError> {
    text.trim()
        .parse::<T>()
        .map_err(|_| DataLoadError::InvalidNumber {
            file: file.to_path_buf(),
            field: field.to_string(),
            value: text.trim().to_string(),
        })
}

fn parse_number_list<T: FromStr>(
    file: &Path,
    field: &str,
    text: &str,
) -> Result<Vec<T>, DataLoadError> {
    text.split_whitespace()
        .map(|token| parse_number::<T>(file, field, token))
        .collect()
}

fn read_file(file: &Path) -> Result<String, DataLoadError> {
    fs::read_to_string(file).map_err(|source| DataLoadError::Io {
        file: file.to_path_buf(),
        source,
    })
}

fn check_count(file: &Path, field: &str, value: usize, limit: usize) -> Result<(), DataLoadError> {
    if value == 0 || value > limit {
        return Err(DataLoadError::CountOutOfRange {
            file: file.to_path_buf(),
            field: field.to_string(),
            value,
            limit,
        });
    }
    Ok(())
}

/// Reads `expected` rows of `expected_columns` numbers each, validating the shape
/// row by row before the caller allocates anything of size N x N.
fn parse_matrix_rows<T: FromStr>(
    file: &Path,
    field: &str,
    rows: &[&str],
    expected_rows: usize,
    expected_columns: usize,
) -> Result<Vec<Vec<T>>, DataLoadError> {
    let shape_error =
        |found: usize, axis: &'static str, expected: usize| DataLoadError::MatrixShape {
            file: file.to_path_buf(),
            field: field.to_string(),
            expected,
            found,
            axis,
        };
    if rows.len() < expected_rows {
        return Err(shape_error(rows.len(), "rows", expected_rows));
    }
    let mut parsed_rows = Vec::with_capacity(expected_rows);
    for row_text in &rows[..expected_rows] {
        let row: Vec<T> = parse_number_list(file, field, row_text)?;
        if row.len() != expected_columns {
            return Err(shape_error(row.len(), "columns", expected_columns));
        }
        parsed_rows.push(row);
    }
    Ok(parsed_rows)
}

fn parse_geodata(geo_path: &Path) -> Result<HashMap<usize, (f64, f64)>, DataLoadError> {
    let mut geo_map = HashMap::new();
    for line in read_file(geo_path)?.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 3 {
            let id: usize = parse_number(geo_path, FIELD_STATION_ID, parts[0])?;
            let lat: f64 = parse_number(geo_path, FIELD_LATITUDE, parts[1])?;
            let lon: f64 = parse_number(geo_path, FIELD_LONGITUDE, parts[2])?;
            geo_map.insert(id, (lat, lon));
        }
    }
    Ok(geo_map)
}

#[derive(Debug, Default)]
struct RawInstance {
    station_ids: Vec<usize>,
    r_plus: Vec<i32>,
    r_minus: Vec<i32>,
    num_clusters: Option<usize>,
    dmax: Option<u32>,
    balance: Option<f64>,
    priority_tolerance: Option<i32>,
    all_priorities: bool,
    distances: Option<Vec<u32>>,
    connectivity: Option<Vec<bool>>,
    priority_rows: Vec<[i32; PRIORITY_TIER_COUNT]>,
}

fn parse_priority_rows(
    file: &Path,
    rows: &[&str],
    num_stations: usize,
) -> Result<Vec<[i32; PRIORITY_TIER_COUNT]>, DataLoadError> {
    if rows.len() < num_stations {
        return Err(DataLoadError::MatrixShape {
            file: file.to_path_buf(),
            field: FIELD_PRIORITY_ROWS.to_string(),
            expected: num_stations,
            found: rows.len(),
            axis: "rows",
        });
    }
    let mut priority_rows = Vec::with_capacity(num_stations);
    for row_text in &rows[..num_stations] {
        let values: Vec<i32> = parse_number_list(file, FIELD_PRIORITY_ROWS, row_text)?;
        let mut tier_flags = [0i32; PRIORITY_TIER_COUNT];
        for (tier_index, value) in values.into_iter().take(PRIORITY_TIER_COUNT).enumerate() {
            tier_flags[tier_index] = value;
        }
        priority_rows.push(tier_flags);
    }
    Ok(priority_rows)
}

fn parse_connectivity(
    file: &Path,
    rows: &[&str],
    num_stations: usize,
) -> Result<Vec<bool>, DataLoadError> {
    let parsed_rows: Vec<Vec<i32>> =
        parse_matrix_rows(file, FIELD_CONNECTIVITY, rows, num_stations, num_stations)?;
    let mut flags = Vec::with_capacity(num_stations * num_stations);
    for (row_index, row) in parsed_rows.iter().enumerate() {
        for (column_index, &value) in row.iter().enumerate() {
            if value != 0 && value != 1 {
                return Err(DataLoadError::ConnectivityNotBinary {
                    file: file.to_path_buf(),
                    row: row_index,
                    column: column_index,
                    value,
                });
            }
            flags.push(value == 1);
        }
    }
    Ok(flags)
}

/// Rows of a matrix end where the next field name begins, so a short matrix
/// is reported as missing rows instead of being parsed into the next section.
fn numeric_rows_after<'a>(tokens: &'a [&'a str], start: usize) -> &'a [&'a str] {
    let row_count = tokens[start..]
        .iter()
        .take_while(|token| !token.starts_with(|first: char| first.is_alphabetic()))
        .count();
    &tokens[start..start + row_count]
}

fn parse_raw_instance(file: &Path, content: &str) -> Result<RawInstance, DataLoadError> {
    let tokens: Vec<&str> = content
        .split([':', '[', ']', '\n', '\r'])
        .map(str::trim)
        .filter(|segment| !segment.is_empty())
        .collect();
    let mut raw = RawInstance::default();
    let mut idx = 0;
    while idx < tokens.len() {
        let key = tokens[idx];
        let value = tokens.get(idx + 1).copied();
        let require_value = |field: &str| {
            value.ok_or_else(|| DataLoadError::MissingField {
                file: file.to_path_buf(),
                field: field.to_string(),
            })
        };
        match key {
            FIELD_STATIONS => {
                raw.station_ids = parse_number_list(file, key, require_value(key)?)?;
                check_count(file, key, raw.station_ids.len(), MAX_STATIONS)?;
            }
            FIELD_NET_FLOW_PLUS => raw.r_plus = parse_number_list(file, key, require_value(key)?)?,
            FIELD_NET_FLOW_MINUS => {
                raw.r_minus = parse_number_list(file, key, require_value(key)?)?;
            }
            FIELD_DISTRICTS => {
                let count: usize = parse_number(file, key, require_value(key)?)?;
                check_count(file, key, count, MAX_DISTRICTS)?;
                raw.num_clusters = Some(count);
            }
            FIELD_DMAX => raw.dmax = Some(parse_number(file, key, require_value(key)?)?),
            FIELD_BALANCE => raw.balance = Some(parse_number(file, key, require_value(key)?)?),
            FIELD_PRIORITY_TOLERANCE => {
                raw.priority_tolerance = Some(parse_number(file, key, require_value(key)?)?);
            }
            FIELD_ALL_PRIORITIES => {
                raw.all_priorities = parse_number::<i32>(file, key, require_value(key)?)? == 1;
            }
            FIELD_DISTANCES | FIELD_CONNECTIVITY | FIELD_PRIORITY_ROWS => {
                require_value(key)?;
                let num_stations = raw.station_ids.len();
                check_count(file, FIELD_STATIONS, num_stations, MAX_STATIONS)?;
                let rows = numeric_rows_after(&tokens, idx + 1);
                match key {
                    FIELD_DISTANCES => {
                        let parsed: Vec<Vec<u32>> =
                            parse_matrix_rows(file, key, rows, num_stations, num_stations)?;
                        raw.distances = Some(parsed.into_iter().flatten().collect());
                    }
                    FIELD_CONNECTIVITY => {
                        raw.connectivity = Some(parse_connectivity(file, rows, num_stations)?);
                    }
                    _ => raw.priority_rows = parse_priority_rows(file, rows, num_stations)?,
                }
                idx += num_stations;
            }
            _ => {}
        }
        idx += 1;
    }
    Ok(raw)
}

// Reason: numeric conversion at a bounded boundary (station counts, distances, SQLite integers) stays far below the lossy range.
#[allow(clippy::cast_possible_truncation)]
fn build_stations(
    geo_path: &Path,
    raw: &RawInstance,
    geo_map: &HashMap<usize, (f64, f64)>,
) -> Result<Vec<Station>, DataLoadError> {
    let mut stations = Vec::with_capacity(raw.station_ids.len());
    for (i, &id) in raw.station_ids.iter().enumerate() {
        let &(lat, lon) = geo_map
            .get(&id)
            .ok_or_else(|| DataLoadError::MissingCoordinates {
                file: geo_path.to_path_buf(),
                station_id: id,
            })?;
        let priority_vector = raw
            .priority_rows
            .get(i)
            .copied()
            .unwrap_or([0; PRIORITY_TIER_COUNT]);
        let tier_value = priority_vector
            .iter()
            .position(|&flag| flag == 1)
            .map_or(DEFAULT_TIER_VALUE, |position| (position + 1) as u8);
        stations.push(Station {
            index: StationIndex(i),
            id: StationId(id),
            lat,
            lon,
            r_plus: raw.r_plus.get(i).copied().unwrap_or(0),
            r_minus: raw.r_minus.get(i).copied().unwrap_or(0),
            priority: PriorityTier::from_u8(tier_value),
            priority_vector,
        });
    }
    Ok(stations)
}

fn require_matrix<T>(file: &Path, field: &str, matrix: Option<T>) -> Result<T, DataLoadError> {
    matrix.ok_or_else(|| DataLoadError::MissingField {
        file: file.to_path_buf(),
        field: field.to_string(),
    })
}

pub fn load_instance_from_files<P1: AsRef<Path>, P2: AsRef<Path>>(
    dat_path: P1,
    geo_path: P2,
) -> Result<ParsedInstance, DataLoadError> {
    let (dat_path, geo_path) = (dat_path.as_ref(), geo_path.as_ref());
    let name = dat_path
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .ok_or_else(|| DataLoadError::MissingFileStem {
            file: dat_path.to_path_buf(),
        })?;
    let raw = parse_raw_instance(dat_path, &read_file(dat_path)?)?;
    let num_stations = raw.station_ids.len();
    check_count(dat_path, FIELD_STATIONS, num_stations, MAX_STATIONS)?;
    let distance_values = require_matrix(dat_path, FIELD_DISTANCES, raw.distances.clone())?;
    let connectivity_flags =
        require_matrix(dat_path, FIELD_CONNECTIVITY, raw.connectivity.clone())?;
    let stations = build_stations(geo_path, &raw, &parse_geodata(geo_path)?)?;

    let distances = DistanceMatrix::new(num_stations, distance_values);
    let connectivity = ConnectivityMatrix::new(num_stations, connectivity_flags);
    let dmax = Meters(raw.dmax.unwrap_or(2500));
    let reachability = ReachabilityMap::build(&distances, &connectivity, num_stations, dmax);
    let priority_buckets = PriorityBuckets::from_stations(&stations);

    Ok(ParsedInstance {
        name,
        num_stations,
        num_clusters: raw.num_clusters.unwrap_or(15),
        stations,
        distances,
        connectivity,
        reachability,
        priority_buckets,
        dmax,
        default_balance: raw.balance.unwrap_or(0.2),
        default_priority: raw.priority_tolerance.unwrap_or(5),
        default_allprior: raw.all_priorities,
    })
}
