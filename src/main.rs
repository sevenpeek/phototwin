use clap::Parser;
use phototwin::cli::{Cli, Command};
use phototwin::fingerprint::extract_features;
use phototwin::quarantine::{build_plan, execute_plan, restore};
use phototwin::report::write_html_report;
use phototwin::scanner::scan_directory;
use phototwin::similarity::{SimilarityConfig, compare_records};

fn main() {
    if let Err(error) = run() {
        eprintln!("error: {error}");
        std::process::exit(1);
    }
}

fn run() -> phototwin::Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Command::Scan {
            directory,
            report,
            cache,
            max_distance,
            min_score,
        } => {
            let cache_path = cache.unwrap_or_else(|| directory.join(".phototwin-cache.json"));
            let outcome = scan_directory(&directory, &cache_path)?;
            let config = SimilarityConfig {
                max_hamming_distance: max_distance,
                min_score,
            };
            let analysis = phototwin::cluster::cluster_similar(&outcome.records, &config);
            write_html_report(&report, &directory, &outcome, &analysis, &config)?;

            println!("Scanned {} images.", outcome.records.len());
            println!(
                "Computed {} new fingerprints; reused {} cached fingerprints.",
                outcome.computed, outcome.cache_hits
            );
            println!(
                "Evaluated {} of {} possible pairs and found {} similar groups.",
                analysis.comparisons,
                analysis.possible_pairs,
                analysis.groups.len()
            );
            if !outcome.warnings.is_empty() {
                println!("Skipped {} unreadable files.", outcome.warnings.len());
            }
            println!("Report: {}", report.display());
        }
        Command::Compare {
            first,
            second,
            max_distance,
            min_score,
        } => {
            let first_record = extract_features(&first)?;
            let second_record = extract_features(&second)?;
            let config = SimilarityConfig {
                max_hamming_distance: max_distance,
                min_score,
            };
            let similarity = compare_records(&first_record, &second_record);
            println!("Hamming distance: {}", similarity.hamming_distance);
            println!("Hash similarity: {:.1}%", similarity.hash_score * 100.0);
            println!("Color similarity: {:.1}%", similarity.color_score * 100.0);
            println!("Aspect similarity: {:.1}%", similarity.aspect_score * 100.0);
            println!("Final score: {:.1}%", similarity.score * 100.0);
            println!(
                "Decision: {}",
                if config.accepts(&similarity) {
                    "similar"
                } else {
                    "different"
                }
            );
        }
        Command::Quarantine {
            directory,
            group,
            vault,
            apply,
            max_distance,
            min_score,
        } => {
            let cache_path = directory.join(".phototwin-cache.json");
            let outcome = scan_directory(&directory, &cache_path)?;
            let config = SimilarityConfig {
                max_hamming_distance: max_distance,
                min_score,
            };
            let analysis = phototwin::cluster::cluster_similar(&outcome.records, &config);
            let vault = vault.unwrap_or_else(|| directory.join(".phototwin-quarantine"));
            let plan = build_plan(&directory, &vault, group, &outcome.records, &analysis)?;

            println!("Group {} keeps: {}", plan.group_number, plan.kept.display());
            for item in &plan.moves {
                println!(
                    "{} -> {}",
                    item.original.display(),
                    item.quarantined.display()
                );
            }
            if apply {
                let manifest = execute_plan(&plan, &vault)?;
                println!("Moved {} images.", plan.moves.len());
                println!("Restore manifest: {}", manifest.display());
            } else {
                println!("Preview only. Add --apply to move these files.");
            }
        }
        Command::Restore { manifest } => {
            let restored = restore(&manifest)?;
            println!("Restored {restored} images.");
        }
        Command::Evaluate {
            dataset,
            output,
            cache,
        } => {
            let cache_path = cache.unwrap_or_else(|| dataset.join(".phototwin-cache.json"));
            let outcome = scan_directory(&dataset, &cache_path)?;
            let rows = phototwin::evaluate::evaluate_thresholds(&outcome.records);
            phototwin::evaluate::write_csv(&output, &rows)?;
            println!(
                "Evaluated {} images across {} threshold combinations.",
                outcome.records.len(),
                rows.len()
            );
            if let Some(best) = phototwin::evaluate::best_row(&rows) {
                let config = SimilarityConfig {
                    max_hamming_distance: best.max_distance,
                    min_score: best.min_score,
                };
                let variant_rows =
                    phototwin::evaluate::evaluate_variants(&outcome.records, &config);
                let variant_output = phototwin::evaluate::variant_output_path(&output);
                phototwin::evaluate::write_variant_csv(&variant_output, &variant_rows)?;
                println!(
                    "Best F1 {:.3}: max-distance {}, min-score {:.2}.",
                    best.f1(),
                    best.max_distance,
                    best.min_score
                );
                println!("Variant CSV: {}", variant_output.display());
            }
            println!("CSV: {}", output.display());
        }
        Command::Benchmark {
            directory,
            output,
            cache,
            max_distance,
            min_score,
            iterations,
        } => {
            let cache_path = cache.unwrap_or_else(|| directory.join(".phototwin-cache.json"));
            let outcome = scan_directory(&directory, &cache_path)?;
            let result = phototwin::benchmark::run_benchmark(
                &outcome.records,
                max_distance,
                min_score,
                iterations,
            );
            phototwin::benchmark::write_csv(&output, max_distance, min_score, &result)?;
            println!("Images: {}", result.images);
            println!(
                "Candidate pairs: {} of {} ({:.1}% reduced).",
                result.candidate_pairs,
                result.possible_pairs,
                result.reduction_ratio() * 100.0
            );
            println!(
                "Average exhaustive/BK-tree time: {:.3}/{:.3} us; speedup {:.2}x.",
                result.exhaustive_nanos as f64 / 1000.0,
                result.bktree_nanos as f64 / 1000.0,
                result.speedup()
            );
            println!("CSV: {}", output.display());
        }
        Command::PrepareDataset {
            source,
            output,
            limit,
            min_source_distance,
        } => {
            let summary =
                phototwin::dataset::prepare_dataset(&source, &output, limit, min_source_distance)?;
            println!(
                "Generated {} images across {} labeled classes.",
                summary.images, summary.classes
            );
            println!("Dataset: {}", summary.output.display());
        }
    }

    Ok(())
}
