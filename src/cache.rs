use crate::error::{PhotoTwinError, Result};
use crate::model::ImageRecord;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::Path;

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct FeatureCache {
    version: u32,
    entries: HashMap<String, ImageRecord>,
}

impl FeatureCache {
    pub fn load(path: &Path) -> Result<Self> {
        if !path.exists() {
            return Ok(Self {
                version: 1,
                entries: HashMap::new(),
            });
        }
        let contents = fs::read_to_string(path)?;
        serde_json::from_str(&contents).map_err(PhotoTwinError::CacheRead)
    }

    pub fn get(&self, path: &Path, file_size: u64, modified_secs: u64) -> Option<ImageRecord> {
        self.entries
            .get(&cache_key(path))
            .filter(|record| record.file_size == file_size && record.modified_secs == modified_secs)
            .cloned()
    }

    pub fn insert(&mut self, record: ImageRecord) {
        self.entries.insert(cache_key(&record.path), record);
    }

    pub fn retain_paths(&mut self, paths: &[ImageRecord]) {
        let valid: std::collections::HashSet<_> =
            paths.iter().map(|record| cache_key(&record.path)).collect();
        self.entries.retain(|key, _| valid.contains(key));
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self).map_err(PhotoTwinError::CacheWrite)?;
        fs::write(path, json)?;
        Ok(())
    }
}

fn cache_key(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/").to_lowercase()
}
