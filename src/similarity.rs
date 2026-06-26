use crate::model::{ImageRecord, Similarity};

#[derive(Debug, Clone)]
pub struct SimilarityConfig {
    pub max_hamming_distance: u32,
    pub min_score: f32,
}

impl SimilarityConfig {
    pub fn accepts(&self, similarity: &Similarity) -> bool {
        similarity.hamming_distance <= self.max_hamming_distance
            && similarity.score >= self.min_score
    }
}

pub fn compare_records(left: &ImageRecord, right: &ImageRecord) -> Similarity {
    let hamming_distance = (left.dhash ^ right.dhash).count_ones();
    let hash_score = 1.0 - hamming_distance as f32 / 64.0;
    let color_score = histogram_intersection(&left.color_histogram, &right.color_histogram);
    let aspect_score = aspect_similarity(left.aspect_ratio(), right.aspect_ratio());
    let score = 0.70 * hash_score + 0.20 * color_score + 0.10 * aspect_score;

    Similarity {
        hamming_distance,
        hash_score,
        color_score,
        aspect_score,
        score,
    }
}

fn histogram_intersection(left: &[f32], right: &[f32]) -> f32 {
    if left.len() != right.len() || left.is_empty() {
        return 0.0;
    }
    let channel_count = 3.0;
    left.iter().zip(right).map(|(a, b)| a.min(*b)).sum::<f32>() / channel_count
}

fn aspect_similarity(left: f32, right: f32) -> f32 {
    if left <= 0.0 || right <= 0.0 {
        return 0.0;
    }
    (left.min(right) / left.max(right)).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn record(hash: u64, histogram: Vec<f32>, width: u32, height: u32) -> ImageRecord {
        ImageRecord {
            path: PathBuf::new(),
            file_size: 0,
            modified_secs: 0,
            width,
            height,
            dhash: hash,
            color_histogram: histogram,
        }
    }

    #[test]
    fn identical_features_score_one() {
        let item = record(42, vec![0.25; 12], 1920, 1080);
        let similarity = compare_records(&item, &item);
        assert_eq!(similarity.hamming_distance, 0);
        assert!((similarity.score - 1.0).abs() < 0.0001);
    }

    #[test]
    fn hamming_distance_counts_changed_bits() {
        let left = record(0b0000, vec![0.25; 12], 100, 100);
        let right = record(0b1011, vec![0.25; 12], 100, 100);
        assert_eq!(compare_records(&left, &right).hamming_distance, 3);
    }
}
