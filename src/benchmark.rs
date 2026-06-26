use crate::bktree::BkTree;
use crate::error::Result;
use crate::model::ImageRecord;
use crate::similarity::{SimilarityConfig, compare_records};
use std::fs;
use std::hint::black_box;
use std::path::Path;
use std::time::Instant;

#[derive(Debug)]
pub struct BenchmarkResult {
    pub images: usize,
    pub possible_pairs: usize,
    pub candidate_pairs: usize,
    pub matched_pairs: usize,
    pub iterations: usize,
    pub exhaustive_nanos: u128,
    pub bktree_nanos: u128,
}

impl BenchmarkResult {
    pub fn reduction_ratio(&self) -> f64 {
        if self.possible_pairs == 0 {
            0.0
        } else {
            1.0 - self.candidate_pairs as f64 / self.possible_pairs as f64
        }
    }

    pub fn speedup(&self) -> f64 {
        if self.bktree_nanos == 0 {
            0.0
        } else {
            self.exhaustive_nanos as f64 / self.bktree_nanos as f64
        }
    }
}

pub fn run_benchmark(
    records: &[ImageRecord],
    max_distance: u32,
    min_score: f32,
    iterations: usize,
) -> BenchmarkResult {
    let iterations = iterations.max(1);
    let config = SimilarityConfig {
        max_hamming_distance: max_distance,
        min_score,
    };
    let mut exhaustive_total = 0_u128;
    let mut bktree_total = 0_u128;
    let mut exhaustive_matches = 0;
    let mut bktree_candidates = 0;
    let mut bktree_matches = 0;

    for _ in 0..iterations {
        let started = Instant::now();
        exhaustive_matches = black_box(exhaustive_search(black_box(records), &config));
        exhaustive_total += started.elapsed().as_nanos();

        let started = Instant::now();
        (bktree_candidates, bktree_matches) = black_box(bktree_search(black_box(records), &config));
        bktree_total += started.elapsed().as_nanos();
    }

    assert_eq!(exhaustive_matches, bktree_matches);
    BenchmarkResult {
        images: records.len(),
        possible_pairs: records
            .len()
            .saturating_mul(records.len().saturating_sub(1))
            / 2,
        candidate_pairs: bktree_candidates,
        matched_pairs: bktree_matches,
        iterations,
        exhaustive_nanos: exhaustive_total / iterations as u128,
        bktree_nanos: bktree_total / iterations as u128,
    }
}

pub fn write_csv(
    output: &Path,
    max_distance: u32,
    min_score: f32,
    result: &BenchmarkResult,
) -> Result<()> {
    let csv = format!(
        "images,max_distance,min_score,iterations,possible_pairs,candidate_pairs,matched_pairs,reduction_percent,exhaustive_us,bktree_us,speedup\n\
         {},{},{:.2},{},{},{},{},{:.2},{:.3},{:.3},{:.3}\n",
        result.images,
        max_distance,
        min_score,
        result.iterations,
        result.possible_pairs,
        result.candidate_pairs,
        result.matched_pairs,
        result.reduction_ratio() * 100.0,
        result.exhaustive_nanos as f64 / 1000.0,
        result.bktree_nanos as f64 / 1000.0,
        result.speedup()
    );
    if let Some(parent) = output.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    fs::write(output, csv)?;
    Ok(())
}

fn exhaustive_search(records: &[ImageRecord], config: &SimilarityConfig) -> usize {
    let mut matches = 0;
    for left in 0..records.len() {
        for right in left + 1..records.len() {
            let similarity = compare_records(&records[left], &records[right]);
            if config.accepts(&similarity) {
                matches += 1;
            }
        }
    }
    matches
}

fn bktree_search(records: &[ImageRecord], config: &SimilarityConfig) -> (usize, usize) {
    let mut tree = BkTree::default();
    let mut candidates = 0;
    let mut matches = 0;
    for (index, record) in records.iter().enumerate() {
        let nearby = tree.query(record.dhash, config.max_hamming_distance);
        candidates += nearby.len();
        for other in nearby {
            let similarity = compare_records(&records[other], record);
            if config.accepts(&similarity) {
                matches += 1;
            }
        }
        tree.insert(record.dhash, index);
    }
    (candidates, matches)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn record(hash: u64) -> ImageRecord {
        ImageRecord {
            path: PathBuf::new(),
            file_size: 0,
            modified_secs: 0,
            width: 1,
            height: 1,
            dhash: hash,
            color_histogram: vec![0.25; 12],
        }
    }

    #[test]
    fn bktree_and_exhaustive_search_find_same_matches() {
        let records = vec![record(0), record(1), record(3), record(u64::MAX)];
        let config = SimilarityConfig {
            max_hamming_distance: 1,
            min_score: 0.9,
        };
        assert_eq!(
            exhaustive_search(&records, &config),
            bktree_search(&records, &config).1
        );
    }

    #[test]
    fn benchmark_reports_pair_reduction() {
        let records = vec![record(0), record(1), record(u64::MAX)];
        let result = run_benchmark(&records, 1, 0.9, 2);
        assert_eq!(result.possible_pairs, 3);
        assert_eq!(result.candidate_pairs, 1);
        assert!(result.reduction_ratio() > 0.6);
    }
}
