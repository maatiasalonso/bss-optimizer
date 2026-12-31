use bss_engine::application::use_cases::paper_grid::{
    PAPER_GRID_SOLVER_MIP_GAP, PAPER_GRID_SOLVER_TIME_LIMIT_SECONDS,
    PAPER_GRID_WALL_CLOCK_CAP_SECONDS,
};
use clap::{Parser, Subcommand, ValueEnum};
use std::path::PathBuf;

const MINIMUM_CLUSTER_COUNT: usize = 1;
const MINIMUM_STALE_ITERATION_LIMIT: usize = 1;

fn parse_cluster_count(text: &str) -> Result<usize, String> {
    let count: usize = text
        .trim()
        .parse()
        .map_err(|_| format!("'{text}' is not a whole number"))?;
    if count < MINIMUM_CLUSTER_COUNT {
        return Err(format!(
            "{count} is below the minimum of {MINIMUM_CLUSTER_COUNT}"
        ));
    }
    Ok(count)
}

fn parse_balance_ratio(text: &str) -> Result<f64, String> {
    let ratio: f64 = text
        .trim()
        .parse()
        .map_err(|_| format!("'{text}' is not a number"))?;
    if !ratio.is_finite() || ratio < 0.0 {
        return Err(format!("{text} is not a finite number of at least 0"));
    }
    Ok(ratio)
}

fn parse_priority_tolerance(text: &str) -> Result<i32, String> {
    let tolerance: i32 = text
        .trim()
        .parse()
        .map_err(|_| format!("'{text}' is not a whole number"))?;
    if tolerance < 0 {
        return Err(format!("{tolerance} is below the minimum of 0"));
    }
    Ok(tolerance)
}

fn parse_stale_iteration_limit(text: &str) -> Result<usize, String> {
    let limit: usize = text
        .trim()
        .parse()
        .map_err(|_| format!("'{text}' is not a whole number"))?;
    if limit < MINIMUM_STALE_ITERATION_LIMIT {
        return Err(format!(
            "{limit} is below the minimum of {MINIMUM_STALE_ITERATION_LIMIT} iteration"
        ));
    }
    Ok(limit)
}

fn parse_solver_mip_gap(text: &str) -> Result<f64, String> {
    let gap: f64 = text
        .trim()
        .parse()
        .map_err(|_| format!("'{text}' is not a number"))?;
    if !gap.is_finite() || gap < 0.0 {
        return Err(format!("{text} is not a finite number at or above 0"));
    }
    Ok(gap)
}

fn parse_solver_time_limit(text: &str) -> Result<f64, String> {
    let seconds: f64 = text
        .trim()
        .parse()
        .map_err(|_| format!("'{text}' is not a number"))?;
    if !seconds.is_finite() || seconds <= 0.0 {
        return Err(format!("{text} is not a finite number above 0"));
    }
    Ok(seconds)
}

#[derive(Parser, Debug)]
#[command(name = "bss-optimizer")]
#[command(about = "Districting and hub-location optimizer for bike-sharing systems", long_about = None)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum MethodArg {
    Kmeans,
    Balanced,
    Grid,
}

impl MethodArg {
    #[must_use]
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Kmeans => "Naive K-Means",
            Self::Balanced => "Balanced / Constrained K-Means",
            Self::Grid => "Manual Geographic Grid (Legacy)",
        }
    }
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Run an optimization process with rich output, SQLite recording, and JSON receipt
    Run {
        #[arg(long, default_value = "data/Ins_PT_452_15.dat")]
        dat_path: PathBuf,

        #[arg(long, default_value = "data/geodata.txt")]
        geo_path: PathBuf,

        #[arg(long, default_value = "districting.db")]
        db_path: PathBuf,

        #[arg(long, default_value = "receipts")]
        receipt_dir: PathBuf,

        #[arg(long, default_value = "districts.geojson")]
        geojson_path: PathBuf,

        #[arg(long, value_enum, default_value_t = MethodArg::Balanced)]
        method: MethodArg,

        #[arg(
            short = 'k',
            long,
            value_parser = parse_cluster_count,
            help = "Number of districts / hubs (overrides instance default)"
        )]
        clusters: Option<usize>,

        #[arg(short, long, default_value_t = 30)]
        iterations: usize,

        #[arg(long, default_value_t = 3)]
        neighborhood_size: usize,

        #[arg(
            long,
            value_parser = parse_solver_time_limit,
            help = "Optional HiGHS time limit per assignment model, in seconds"
        )]
        solver_time_limit: Option<f64>,

        #[arg(
            long,
            value_parser = parse_solver_mip_gap,
            help = "Optional relative gap at which HiGHS stops an assignment model (the paper used 0.02)"
        )]
        solver_mip_gap: Option<f64>,

        #[arg(
            long,
            value_parser = parse_stale_iteration_limit,
            help = "Stop after this many consecutive iterations without improvement (the paper used a quarter of the iterations)"
        )]
        max_stale_iterations: Option<usize>,

        #[arg(
            long,
            conflicts_with = "method",
            help = "Grid-cell rule of the paper: a station goes only to a hub in its own grid cell or in a cell beside it, and a hub swap stays within those cells. It brings its own grid, so it cannot be combined with --method"
        )]
        neighbor_cells: bool,

        #[arg(short, long, value_parser = parse_balance_ratio)]
        balance: Option<f64>,

        #[arg(short, long, value_parser = parse_priority_tolerance)]
        priority: Option<i32>,

        #[arg(long)]
        allprior: Option<bool>,

        #[arg(short, long, default_value_t = 42)]
        seed: u64,
    },

    /// List previous optimization runs stored in SQLite
    List {
        #[arg(long, default_value = "districting.db")]
        db_path: PathBuf,
    },

    /// Run a parameter sweep across multiple district counts (K) to study trade-offs
    Sweep {
        #[arg(long, default_value = "data/Ins_PT_452_15.dat")]
        dat_path: PathBuf,

        #[arg(long, default_value = "data/geodata.txt")]
        geo_path: PathBuf,

        #[arg(long, default_value = "districting.db")]
        db_path: PathBuf,

        #[arg(long, value_enum, default_value_t = MethodArg::Balanced)]
        method: MethodArg,

        #[arg(
            short = 'k',
            long,
            default_value = "8,10,12,14,16,18,20",
            help = "Comma-separated list of district counts to test"
        )]
        clusters: String,

        #[arg(short, long, default_value_t = 30)]
        iterations: usize,

        #[arg(short, long, value_parser = parse_balance_ratio)]
        balance: Option<f64>,

        #[arg(short, long, value_parser = parse_priority_tolerance)]
        priority: Option<i32>,
    },

    /// Analyze historical runs in SQLite to identify strategic hubs and fleet scaling
    Analyze {
        #[arg(long, default_value = "districting.db")]
        db_path: PathBuf,
    },

    /// Run a comparative benchmark across clustering methods
    Benchmark {
        #[arg(long, default_value = "data/Ins_PT_452_15.dat")]
        dat_path: PathBuf,

        #[arg(long, default_value = "data/geodata.txt")]
        geo_path: PathBuf,

        #[arg(short, long, default_value_t = 20)]
        iterations: usize,

        #[arg(short, long, default_value_t = 3)]
        runs: usize,
    },

    /// Measure the paper's (alpha, beta) grid on every instance, check each result and store the report
    PaperGrid {
        #[arg(long, default_value = "benchmarks/paper-grid.json")]
        out: PathBuf,

        #[arg(long, default_value = "data/geodata.txt")]
        geo_path: PathBuf,

        #[arg(long, help = "Run only the quick cell (for tests)")]
        quick: bool,

        #[arg(
            long,
            default_value_t = PAPER_GRID_SOLVER_TIME_LIMIT_SECONDS,
            value_parser = parse_solver_time_limit,
            help = "HiGHS time limit per assignment model, in seconds"
        )]
        solver_time_limit: f64,

        #[arg(
            long,
            default_value_t = PAPER_GRID_SOLVER_MIP_GAP,
            value_parser = parse_solver_mip_gap,
            help = "Relative gap at which HiGHS stops an assignment model"
        )]
        solver_mip_gap: f64,

        #[arg(
            long,
            default_value_t = PAPER_GRID_WALL_CLOCK_CAP_SECONDS,
            help = "Wall-clock cap for the whole grid, in seconds"
        )]
        wall_clock_cap_seconds: u64,

        #[arg(long, help = "Skip the runs and read the stored report at --out")]
        from_file: bool,

        #[arg(
            long,
            help = "Replace the text between the paper-grid markers of --readme with the table"
        )]
        update_readme: bool,

        #[arg(long, default_value = "README.md")]
        readme: PathBuf,

        #[arg(
            long,
            default_value = "benchmarks/original-2020-baseline.json",
            help = "Stored runs of the original implementation; --update-readme sets them beside the grid where --readme has the original-baseline markers"
        )]
        baseline: PathBuf,
    },
}

#[cfg(test)]
mod tests {
    use super::{Cli, Commands};
    use clap::Parser;

    #[test]
    fn run_accepts_solver_time_limit() {
        let cli = Cli::try_parse_from(["bss-optimizer", "run", "--solver-time-limit", "1.5"])
            .expect("valid solver time limit");

        match cli.command {
            Commands::Run {
                solver_time_limit, ..
            } => assert_eq!(solver_time_limit, Some(1.5)),
            _ => panic!("expected run command"),
        }
    }

    #[test]
    fn run_accepts_the_stop_rule_of_the_paper() {
        let cli = Cli::try_parse_from([
            "bss-optimizer",
            "run",
            "--solver-mip-gap",
            "0.02",
            "--max-stale-iterations",
            "75",
        ])
        .expect("valid stop rule");

        match cli.command {
            Commands::Run {
                solver_mip_gap,
                max_stale_iterations,
                ..
            } => {
                assert_eq!(solver_mip_gap, Some(0.02));
                assert_eq!(max_stale_iterations, Some(75));
            }
            _ => panic!("expected run command"),
        }
    }

    #[test]
    fn run_accepts_the_neighbour_cell_rule_of_the_paper() {
        let cli = Cli::try_parse_from(["bss-optimizer", "run", "--neighbor-cells"])
            .expect("the rule needs no value");

        match cli.command {
            Commands::Run { neighbor_cells, .. } => assert!(neighbor_cells),
            _ => panic!("expected run command"),
        }
    }

    #[test]
    fn run_refuses_the_neighbour_cell_rule_together_with_a_method() {
        // The rule brings its own grid; a clustering method beside it would be silently ignored.
        let refused = Cli::try_parse_from([
            "bss-optimizer",
            "run",
            "--neighbor-cells",
            "--method",
            "grid",
        ]);
        assert!(refused.is_err());
    }

    #[test]
    fn run_refuses_a_gap_or_a_stale_limit_that_cannot_stop_a_search() {
        for refused_arguments in [
            ["--solver-mip-gap=-0.1"],
            ["--solver-mip-gap=NaN"],
            ["--solver-mip-gap=inf"],
            ["--max-stale-iterations=0"],
        ] {
            let mut arguments = vec!["bss-optimizer", "run"];
            arguments.extend(refused_arguments);
            assert!(
                Cli::try_parse_from(arguments).is_err(),
                "{refused_arguments:?} must be refused"
            );
        }
    }
}
