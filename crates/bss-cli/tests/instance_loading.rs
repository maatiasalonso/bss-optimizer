use bss_optimizer::domain::{Meters, StationIndex};
use bss_optimizer::infrastructure::data_loader::{
    load_instance_from_files, DataLoadError, MAX_STATIONS,
};
use std::fs;
use std::path::{Path, PathBuf};

const GEODATA_PATH: &str = "data/geodata.txt";
const EXPECTED_INSTANCES: [(&str, &str, usize, usize); 3] = [
    ("data/Ins_PT_452_15.dat", "Ins_PT_452_15", 452, 15),
    ("data/PT_V1.dat", "PT_V1", 224, 7),
    ("data/PT_V2.dat", "PT_V2", 228, 7),
];
const FULL_INSTANCE_PATH: &str = "data/Ins_PT_452_15.dat";
const SYNTHETIC_DMAX: u32 = 1000;

fn workspace_path(relative_path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crate directory has parent")
        .parent()
        .expect("crates directory has workspace root parent")
        .join(relative_path)
}

fn scratch_directory(test_name: &str) -> PathBuf {
    let directory = std::env::temp_dir().join(format!("bss_instance_loading_{test_name}"));
    fs::create_dir_all(&directory).expect("scratch directory must be creatable");
    directory
}

fn tab_row(values: &[u32]) -> String {
    values
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join("\t")
}

/// Writes a synthetic instance file plus a matching geodata file.
// Reason: fixture builder; readability over allocation count.
#[allow(clippy::format_push_string, clippy::format_collect)]
fn write_synthetic_instance(
    directory: &Path,
    station_ids: &[usize],
    cl: &str,
    dist_rows: &[Vec<u32>],
    acc_rows: &[Vec<u32>],
) -> (PathBuf, PathBuf) {
    let mut content = format!(
        "ESTACIONES:[{}]\n",
        station_ids
            .iter()
            .map(usize::to_string)
            .collect::<Vec<_>>()
            .join("\t")
    );
    let flow_values = vec!["1"; station_ids.len()].join("\t");
    content.push_str(&format!("r_mas:[{flow_values}]\nr_menos:[{flow_values}]\n"));
    content.push_str(&format!(
        "cl:\t{cl}\nbalance:\t0.2\nprioridad:\t5\ndmax:\t{SYNTHETIC_DMAX}\nrestrc_allprior:0\n"
    ));
    for (field, rows) in [("dist", dist_rows), ("acc", acc_rows)] {
        content.push_str(&format!("{field}:\n"));
        for row in rows {
            content.push_str(&format!("[{}]\n", tab_row(row)));
        }
    }
    content.push_str("prior:\n");
    for _ in station_ids {
        content.push_str("[1\t0\t0\t0]\n");
    }
    let geo_content: String = station_ids
        .iter()
        .map(|id| format!("{id}\t19.4\t-99.1\n"))
        .collect();
    let dat_path = directory.join("Synthetic.dat");
    let geo_path = directory.join("geo.txt");
    fs::write(&dat_path, content).expect("dat must be writable");
    fs::write(&geo_path, geo_content).expect("geo must be writable");
    (dat_path, geo_path)
}

fn two_station_matrices() -> (Vec<Vec<u32>>, Vec<Vec<u32>>) {
    (vec![vec![0, 10], vec![10, 0]], vec![vec![1, 1], vec![1, 1]])
}

#[test]
fn all_paper_instances_load_with_their_own_name_count_and_k() {
    for (dat_path, name, station_count, district_count) in EXPECTED_INSTANCES {
        let instance = load_instance_from_files(
            workspace_path(dat_path),
            workspace_path(GEODATA_PATH),
        )
        .unwrap_or_else(|error| panic!("{dat_path} must load: {error}"));
        assert_eq!(instance.name, name);
        assert_eq!(instance.num_stations, station_count);
        assert_eq!(instance.stations.len(), station_count);
        assert_eq!(instance.num_clusters, district_count);
        assert!(instance
            .stations
            .iter()
            .all(|s| s.lat != 0.0 && s.lon != 0.0));
    }
}

#[test]
fn reachability_honours_connectivity_matrix() {
    let instance = load_instance_from_files(
        workspace_path(FULL_INSTANCE_PATH),
        workspace_path(GEODATA_PATH),
    )
    .unwrap();
    let excluded_count = instance
        .connectivity
        .count_pairs_excluded_within_dmax(&instance.distances, instance.dmax);
    println!("pairs within dmax excluded by acc = 0: {excluded_count}");
    assert!(
        excluded_count > 0,
        "acc must exclude some pairs within dmax"
    );

    let mut reachable_pair_count = 0;
    for i in 0..instance.num_stations {
        let from = StationIndex(i);
        for &to in instance.reachability.reachable_from(from) {
            reachable_pair_count += 1;
            assert!(
                instance.connectivity.is_connected(from, to),
                "acc 0 pair reachable: {i} -> {}",
                to.0
            );
            assert!(instance.distances.dist(from, to) <= instance.dmax);
        }
    }
    let within_dmax_pair_count: usize = (0..instance.num_stations)
        .map(|i| {
            (0..instance.num_stations)
                .filter(|&j| {
                    instance.distances.dist(StationIndex(i), StationIndex(j))
                        <= Meters(instance.dmax.0)
                })
                .count()
        })
        .sum();
    assert_eq!(
        within_dmax_pair_count - reachable_pair_count,
        excluded_count
    );
}

#[test]
fn broken_number_is_a_typed_error() {
    let directory = scratch_directory("broken_number");
    let (mut dist_rows, acc_rows) = (two_station_matrices().0, two_station_matrices().1);
    let (dat_path, geo_path) =
        write_synthetic_instance(&directory, &[1, 2], "2", &dist_rows, &acc_rows);
    let broken = fs::read_to_string(&dat_path)
        .unwrap()
        .replace("dmax:\t1000", "dmax:\t10x0");
    fs::write(&dat_path, broken).unwrap();
    let error = load_instance_from_files(&dat_path, &geo_path).unwrap_err();
    match &error {
        DataLoadError::InvalidNumber { file, field, value } => {
            assert_eq!(file, &dat_path);
            assert_eq!(field, "dmax");
            assert_eq!(value, "10x0");
        }
        other => panic!("expected InvalidNumber, got {other:?}"),
    }
    assert!(error.to_string().contains("Synthetic.dat") && error.to_string().contains("dmax"));

    dist_rows[0][1] = 7;
    let (dat_path, geo_path) =
        write_synthetic_instance(&directory, &[1, 2], "2", &dist_rows, &acc_rows);
    let broken = fs::read_to_string(&dat_path)
        .unwrap()
        .replace("\t7]", "\tseven]");
    fs::write(&dat_path, broken).unwrap();
    assert!(matches!(
        load_instance_from_files(&dat_path, &geo_path),
        Err(DataLoadError::InvalidNumber { field, .. }) if field == "dist"
    ));
}

#[test]
fn station_without_coordinates_is_an_error() {
    let directory = scratch_directory("missing_coordinates");
    let (dist_rows, acc_rows) = two_station_matrices();
    let (dat_path, geo_path) =
        write_synthetic_instance(&directory, &[1, 2], "2", &dist_rows, &acc_rows);
    fs::write(&geo_path, "1\t19.4\t-99.1\n").unwrap();
    assert!(matches!(
        load_instance_from_files(&dat_path, &geo_path),
        Err(DataLoadError::MissingCoordinates { station_id: 2, .. })
    ));
}

#[test]
fn oversized_station_count_is_rejected() {
    let directory = scratch_directory("oversized");
    let station_ids: Vec<usize> = (1..=MAX_STATIONS + 1).collect();
    let (dat_path, geo_path) = write_synthetic_instance(&directory, &station_ids, "2", &[], &[]);
    assert!(matches!(
        load_instance_from_files(&dat_path, &geo_path),
        Err(DataLoadError::CountOutOfRange { field, value, limit, .. })
            if field == "ESTACIONES" && value == MAX_STATIONS + 1 && limit == MAX_STATIONS
    ));

    let (dist_rows, acc_rows) = two_station_matrices();
    for bad_district_count in ["0", "100000"] {
        let (dat_path, geo_path) = write_synthetic_instance(
            &directory,
            &[1, 2],
            bad_district_count,
            &dist_rows,
            &acc_rows,
        );
        assert!(matches!(
            load_instance_from_files(&dat_path, &geo_path),
            Err(DataLoadError::CountOutOfRange { field, .. }) if field == "cl"
        ));
    }
}

#[test]
fn ragged_matrix_is_rejected() {
    let directory = scratch_directory("ragged");
    let (dist_rows, acc_rows) = two_station_matrices();

    let ragged_columns = vec![vec![0, 10, 5], vec![10, 0]];
    let (dat_path, geo_path) =
        write_synthetic_instance(&directory, &[1, 2], "2", &ragged_columns, &acc_rows);
    assert!(matches!(
        load_instance_from_files(&dat_path, &geo_path),
        Err(DataLoadError::MatrixShape { field, axis: "columns", expected: 2, found: 3, .. }) if field == "dist"
    ));

    let missing_rows = vec![vec![1, 1]];
    let (dat_path, geo_path) =
        write_synthetic_instance(&directory, &[1, 2], "2", &dist_rows, &missing_rows);
    assert!(matches!(
        load_instance_from_files(&dat_path, &geo_path),
        Err(DataLoadError::MatrixShape { field, axis: "rows", expected: 2, found, .. })
            if field == "acc" && found < 2
    ));
}

const VALID_FLOWS_LINE: &str = "r_mas:[1\t1]\n";

/// Loads the valid two-station fixture after one textual edit, so each test breaks exactly one rule.
fn load_after_edit(
    test_name: &str,
    dist_rows: &[Vec<u32>],
    edit_content: impl Fn(&str) -> String,
) -> Result<bss_optimizer::infrastructure::data_loader::ParsedInstance, DataLoadError> {
    let directory = scratch_directory(test_name);
    let (_, acc_rows) = two_station_matrices();
    let (dat_path, geo_path) =
        write_synthetic_instance(&directory, &[1, 2], "2", dist_rows, &acc_rows);
    let edited = edit_content(&fs::read_to_string(&dat_path).unwrap());
    fs::write(&dat_path, edited).unwrap();
    load_instance_from_files(&dat_path, &geo_path)
}

fn load_after_text_edit(
    test_name: &str,
    from: &str,
    to: &str,
) -> Result<bss_optimizer::infrastructure::data_loader::ParsedInstance, DataLoadError> {
    let dist_rows = two_station_matrices().0;
    load_after_edit(test_name, &dist_rows, |content| {
        assert!(content.contains(from), "fixture lacks {from:?}");
        content.replacen(from, to, 1)
    })
}

fn assert_value_out_of_range(
    result: Result<impl std::fmt::Debug, DataLoadError>,
    field_prefix: &str,
) {
    let error = result.unwrap_err();
    match &error {
        DataLoadError::ValueOutOfRange { field, .. } => {
            assert!(field.starts_with(field_prefix), "{error}");
            assert!(error.to_string().contains(field_prefix), "{error}");
        }
        other => panic!("expected ValueOutOfRange for {field_prefix}, got {other:?}"),
    }
}

#[test]
fn valid_synthetic_instance_loads_and_unknown_trailing_key_is_accepted() {
    let result = load_after_edit("valid_fixture", &two_station_matrices().0, |content| {
        format!("{content}criterio:1\nunknown_key:\t9\n")
    });
    assert!(result.is_ok(), "{result:?}");
}

#[test]
fn cluster_count_above_station_count_is_rejected() {
    let result = load_after_text_edit("cl_above_n", "cl:\t2", "cl:\t3");
    assert!(matches!(
        result,
        Err(DataLoadError::CountOutOfRange { field, value: 3, limit: 2, .. }) if field == "cl"
    ));
}

#[test]
fn missing_flow_vector_is_a_missing_field() {
    for (field, line) in [("r_mas", "r_mas:[1\t1]\n"), ("r_menos", "r_menos:[1\t1]\n")] {
        let result = load_after_text_edit("flow_missing", line, "");
        assert!(
            matches!(
                &result,
                Err(DataLoadError::MissingField { field: named, .. }) if named == field
            ),
            "{result:?}"
        );
    }
}

#[test]
fn short_and_long_flow_vectors_are_rejected() {
    for (field, bad_line) in [
        ("r_mas", "r_mas:[1]\n"),
        ("r_mas", "r_mas:[1\t1\t1]\n"),
        ("r_menos", "r_menos:[1]\n"),
        ("r_menos", "r_menos:[1\t1\t1]\n"),
    ] {
        let original = format!("{field}:[1\t1]\n");
        let result = load_after_text_edit("flow_length", &original, bad_line);
        assert!(
            matches!(
                &result,
                Err(DataLoadError::MatrixShape { field: named, expected: 2, .. }) if named == field
            ),
            "{result:?}"
        );
    }
}

#[test]
fn negative_flow_is_rejected_with_its_position() {
    assert_value_out_of_range(
        load_after_text_edit("neg_r_mas", VALID_FLOWS_LINE, "r_mas:[1\t-3]\n"),
        "r_mas[1]",
    );
    assert_value_out_of_range(
        load_after_text_edit("neg_r_menos", "r_menos:[1\t1]", "r_menos:[-1\t1]"),
        "r_menos[0]",
    );
}

#[test]
fn balance_must_be_a_finite_non_negative_number() {
    for bad_balance in ["NaN", "inf", "-0.5"] {
        assert_value_out_of_range(
            load_after_text_edit(
                "bad_balance",
                "balance:\t0.2",
                &format!("balance:\t{bad_balance}"),
            ),
            "balance",
        );
    }
}

#[test]
fn all_priorities_flag_must_be_zero_or_one() {
    assert_value_out_of_range(
        load_after_text_edit("bad_allprior", "restrc_allprior:0", "restrc_allprior:7"),
        "restrc_allprior",
    );
}

#[test]
fn priority_flag_must_be_zero_or_one() {
    assert_value_out_of_range(
        load_after_text_edit("bad_prior_flag", "[1\t0\t0\t0]", "[2\t0\t0\t0]"),
        "prior[0][0]",
    );
}

#[test]
fn duplicate_station_id_is_rejected() {
    let result = load_after_text_edit("duplicate_id", "ESTACIONES:[1\t2]", "ESTACIONES:[1\t1]");
    assert!(matches!(
        result,
        Err(DataLoadError::DuplicateStationId { station_id: 1, .. })
    ));
}

#[test]
fn distance_diagonal_must_be_zero() {
    let result = load_after_edit("dist_diagonal", &[vec![5, 10], vec![10, 0]], str::to_string);
    assert_value_out_of_range(result, "dist[0][0]");
}

#[test]
fn distance_matrix_must_be_symmetric() {
    let result = load_after_edit(
        "dist_asymmetric",
        &[vec![0, 10], vec![11, 0]],
        str::to_string,
    );
    assert!(matches!(
        result,
        Err(DataLoadError::DistanceNotSymmetric {
            row: 0,
            column: 1,
            ..
        })
    ));
}

#[test]
fn connectivity_diagonal_must_be_one() {
    let directory = scratch_directory("acc_diagonal");
    let (dist_rows, _) = two_station_matrices();
    let (dat_path, geo_path) = write_synthetic_instance(
        &directory,
        &[1, 2],
        "2",
        &dist_rows,
        &[vec![0, 1], vec![1, 1]],
    );
    assert_value_out_of_range(load_instance_from_files(&dat_path, &geo_path), "acc[0][0]");
}

#[test]
fn distances_too_large_for_the_u32_objective_are_rejected() {
    let huge = 3_000_000_000;
    let result = load_after_edit("dist_huge", &[vec![0, huge], vec![huge, 0]], str::to_string);
    assert!(matches!(
        result,
        Err(DataLoadError::DistanceSumTooLarge { num_stations: 2, largest_distance, .. }) if largest_distance == huge
    ));
}
