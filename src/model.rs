use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImageRecord {
    pub path: PathBuf,
    pub file_size: u64,
    pub modified_secs: u64,
    pub width: u32,
    pub height: u32,
    pub dhash: u64,
    pub color_histogram: Vec<f32>,
}

impl ImageRecord {
    pub fn pixel_count(&self) -> u64 {
        u64::from(self.width) * u64::from(self.height)
    }

    pub fn aspect_ratio(&self) -> f32 {
        if self.height == 0 {
            0.0
        } else {
            self.width as f32 / self.height as f32
        }
    }
}

pub fn recommended_index(group: &[usize], records: &[ImageRecord]) -> Option<usize> {
    group
        .iter()
        .copied()
        .max_by_key(|index| (records[*index].pixel_count(), records[*index].file_size))
}

#[derive(Debug, Clone)]
pub struct Similarity {
    pub hamming_distance: u32,
    pub hash_score: f32,
    pub color_score: f32,
    pub aspect_score: f32,
    pub score: f32,
}
