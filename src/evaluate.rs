use crate::error::Result;
use crate::model::ImageRecord;
use crate::similarity::{SimilarityConfig, compare_records};
use std::fmt::Write;
use std::fs;
use std::path::Path;

const DISTANCES: [u32; 5] = [4, 6, 8, 10, 12];
const SCORES: [f32; 5] = [0.70, 0.75, 0.80, 0.85, 0.90];

#[derive(Debug, Clone)]
pub struct EvaluationRow {
    pub max_distance: u32,
    pub min_score: f32,
    pub true_positive: usize,
    pub false_positive: usize,
    pub true_negative: usize,
    pub false_negative: usize,
}

#[derive(Debug)]
pub struct VariantEvaluationRow {
    pub variant: String,
    pub samples: usize,
    pub detected: usize,
    pub average_score: f64,
    pub average_hamming: f64,
}

impl VariantEvaluationRow {
    pub fn recall(&self) -> f64 {
        ratio(self.detected, self.samples)
    }
}

impl EvaluationRow {
    pub fn precision(&self) -> f64 {
        ratio(self.true_positive, self.true_positive + self.false_positive)
    }

    pub fn recall(&self) -> f64 {
        ratio(self.true_positive, self.true_positive + self.false_negative)
    }

    pub fn accuracy(&self) -> f64 {
        ratio(
            self.true_positive + self.true_negative,
            self.true_positive + self.false_positive + self.true_negative + self.false_negative,
        )
    }

    pub fn f1(&self) -> f64 {
        let precision = self.precision();
        let recall = self.recall();
        if precision + recall == 0.0 {
            0.0
        } else {
            2.0 * precision * recall / (precision + recall)
        }
    }
}

pub fn evaluate_thresholds(records: &[ImageRecord]) -> Vec<EvaluationRow> {
    let pairs: Vec<_> = (0..records.len())
        .flat_map(|left| {
            (left + 1..records.len()).map(move |right| {
                let expected = class_label(&records[left]) == class_label(&records[right]);
                let similarity = compare_records(&records[left], &records[right]);
                (expected, similarity)
            })
        })
        .collect();

    let mut rows = Vec::new();
    for max_distance in DISTANCES {
        for min_score in SCORES {
            let config = SimilarityConfig {
                max_hamming_distance: max_distance,
                min_score,
            };
            let mut row = EvaluationRow {
                max_distance,
                min_score,
                true_positive: 0,
                false_positive: 0,
                true_negative: 0,
                false_negative: 0,
            };

            for (expected, similarity) in &pairs {
                match (*expected, config.accepts(similarity)) {
                    (true, true) => row.true_positive += 1,
                    (false, true) => row.false_positive += 1,
                    (false, false) => row.true_negative += 1,
                    (true, false) => row.false_negative += 1,
                }
            }
            rows.push(row);
        }
    }
    rows
}

pub fn write_csv(output: &Path, rows: &[EvaluationRow]) -> Result<()> {
    let mut csv = String::from("max_distance,min_score,tp,fp,tn,fn,precision,recall,accuracy,f1\n");
    for row in rows {
        writeln!(
            csv,
            "{},{:.2},{},{},{},{},{:.4},{:.4},{:.4},{:.4}",
            row.max_distance,
            row.min_score,
            row.true_positive,
            row.false_positive,
            row.true_negative,
            row.false_negative,
            row.precision(),
            row.recall(),
            row.accuracy(),
            row.f1()
        )
        .expect("writing to String cannot fail");
    }
    if let Some(parent) = output.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    fs::write(output, csv)?;
    Ok(())
}

pub fn best_row(rows: &[EvaluationRow]) -> Option<&EvaluationRow> {
    rows.iter().max_by(|left, right| {
        left.f1()
            .total_cmp(&right.f1())
            .then_with(|| left.accuracy().total_cmp(&right.accuracy()))
    })
}

pub fn evaluate_variants(
    records: &[ImageRecord],
    config: &SimilarityConfig,
) -> Vec<VariantEvaluationRow> {
    #[derive(Default)]
    struct Totals {
        samples: usize,
        detected: usize,
        score: f64,
        hamming: u64,
    }

    let mut classes = std::collections::BTreeMap::<String, Vec<&ImageRecord>>::new();
    for record in records {
        classes.entry(class_label(record)).or_default().push(record);
    }
    let mut variants = std::collections::BTreeMap::<String, Totals>::new();

    for class in classes.values() {
        let Some(original) = class
            .iter()
            .find(|record| file_name(record) == "original.png")
        else {
            continue;
        };
        for candidate in class {
            let variant = file_name(candidate);
            if variant == "original.png" {
                continue;
            }
            let similarity = compare_records(original, candidate);
            let totals = variants.entry(variant).or_default();
            totals.samples += 1;
            totals.detected += usize::from(config.accepts(&similarity));
            totals.score += f64::from(similarity.score);
            totals.hamming += u64::from(similarity.hamming_distance);
        }
    }

    variants
        .into_iter()
        .map(|(variant, totals)| VariantEvaluationRow {
            variant,
            samples: totals.samples,
            detected: totals.detected,
            average_score: totals.score / totals.samples.max(1) as f64,
            average_hamming: totals.hamming as f64 / totals.samples.max(1) as f64,
        })
        .collect()
}

pub fn write_variant_csv(output: &Path, rows: &[VariantEvaluationRow]) -> Result<()> {
    let mut csv = String::from("variant,samples,detected,recall,average_score,average_hamming\n");
    for row in rows {
        writeln!(
            csv,
            "{},{},{},{:.4},{:.4},{:.3}",
            row.variant,
            row.samples,
            row.detected,
            row.recall(),
            row.average_score,
            row.average_hamming
        )
        .expect("writing to String cannot fail");
    }
    if let Some(parent) = output.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    fs::write(output, csv)?;
    Ok(())
}

pub fn variant_output_path(evaluation_output: &Path) -> std::path::PathBuf {
    let stem = evaluation_output
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or("phototwin-evaluation");
    evaluation_output.with_file_name(format!("{stem}-variants.csv"))
}

fn class_label(record: &ImageRecord) -> String {
    record
        .path
        .parent()
        .and_then(Path::file_name)
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned())
}

fn file_name(record: &ImageRecord) -> String {
    record
        .path
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned())
}

fn ratio(numerator: usize, denominator: usize) -> f64 {
    if denominator == 0 {
        0.0
    } else {
        numerator as f64 / denominator as f64
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn record(class: &str, name: &str, hash: u64) -> ImageRecord {
        ImageRecord {
            path: PathBuf::from(class).join(name),
            file_size: 1,
            modified_secs: 0,
            width: 100,
            height: 100,
            dhash: hash,
            color_histogram: vec![0.25; 12],
        }
    }

    #[test]
    fn perfect_threshold_produces_perfect_metrics() {
        let records = vec![
            record("class-a", "a1.jpg", 0),
            record("class-a", "a2.jpg", 1),
            record("class-b", "b1.jpg", u64::MAX),
            record("class-b", "b2.jpg", u64::MAX - 1),
        ];
        let rows = evaluate_thresholds(&records);
        let best = best_row(&rows).expect("evaluation row");
        assert_eq!(best.f1(), 1.0);
        assert_eq!(best.accuracy(), 1.0);
    }

    #[test]
    fn variant_evaluation_compares_each_variant_with_original() {
        let records = vec![
            record("class-a", "original.png", 0),
            record("class-a", "resized.png", 1),
            record("class-b", "original.png", u64::MAX),
            record("class-b", "resized.png", u64::MAX - 1),
        ];
        let rows = evaluate_variants(
            &records,
            &SimilarityConfig {
                max_hamming_distance: 1,
                min_score: 0.9,
            },
        );
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].samples, 2);
        assert_eq!(rows[0].recall(), 1.0);
    }
}
