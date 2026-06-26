use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Debug, Parser)]
#[command(
    name = "phototwin",
    version,
    about = "Find visually similar local images with perceptual hashing"
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Scan a directory, group similar images, and generate an HTML report.
    Scan {
        directory: PathBuf,

        #[arg(short, long, default_value = "phototwin-report.html")]
        report: PathBuf,

        #[arg(long)]
        cache: Option<PathBuf>,

        #[arg(long, default_value_t = 10, value_parser = clap::value_parser!(u32).range(0..=64))]
        max_distance: u32,

        #[arg(long, default_value_t = 0.75, value_parser = parse_score)]
        min_score: f32,
    },

    /// Compare two images and print their feature similarity.
    Compare {
        first: PathBuf,
        second: PathBuf,

        #[arg(long, default_value_t = 10, value_parser = clap::value_parser!(u32).range(0..=64))]
        max_distance: u32,

        #[arg(long, default_value_t = 0.75, value_parser = parse_score)]
        min_score: f32,
    },

    /// Preview or move non-recommended images from one similar group.
    Quarantine {
        directory: PathBuf,

        #[arg(long, value_parser = parse_positive_usize)]
        group: usize,

        #[arg(long)]
        vault: Option<PathBuf>,

        #[arg(long)]
        apply: bool,

        #[arg(long, default_value_t = 10, value_parser = clap::value_parser!(u32).range(0..=64))]
        max_distance: u32,

        #[arg(long, default_value_t = 0.75, value_parser = parse_score)]
        min_score: f32,
    },

    /// Restore all files recorded in a quarantine manifest.
    Restore { manifest: PathBuf },

    /// Evaluate threshold combinations on a labeled directory dataset.
    Evaluate {
        dataset: PathBuf,

        #[arg(short, long, default_value = "phototwin-evaluation.csv")]
        output: PathBuf,

        #[arg(long)]
        cache: Option<PathBuf>,
    },

    /// Compare exhaustive pair search with BK-tree candidate search.
    Benchmark {
        directory: PathBuf,

        #[arg(short, long, default_value = "phototwin-benchmark.csv")]
        output: PathBuf,

        #[arg(long)]
        cache: Option<PathBuf>,

        #[arg(long, default_value_t = 10, value_parser = clap::value_parser!(u32).range(0..=64))]
        max_distance: u32,

        #[arg(long, default_value_t = 0.75, value_parser = parse_score)]
        min_score: f32,

        #[arg(long, default_value_t = 10, value_parser = parse_positive_usize)]
        iterations: usize,
    },

    /// Build a labeled robustness dataset from source images.
    PrepareDataset {
        source: PathBuf,
        output: PathBuf,

        #[arg(long, default_value_t = 20, value_parser = parse_positive_usize)]
        limit: usize,

        #[arg(long, default_value_t = 18, value_parser = clap::value_parser!(u32).range(0..=64))]
        min_source_distance: u32,
    },
}

fn parse_score(value: &str) -> std::result::Result<f32, String> {
    let score: f32 = value
        .parse()
        .map_err(|_| "score must be a number between 0 and 1".to_owned())?;
    if (0.0..=1.0).contains(&score) {
        Ok(score)
    } else {
        Err("score must be between 0 and 1".to_owned())
    }
}

fn parse_positive_usize(value: &str) -> std::result::Result<usize, String> {
    let number: usize = value
        .parse()
        .map_err(|_| "group must be a positive integer".to_owned())?;
    if number > 0 {
        Ok(number)
    } else {
        Err("group must be greater than zero".to_owned())
    }
}
