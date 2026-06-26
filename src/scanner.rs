use crate::cache::FeatureCache;
use crate::error::{PhotoTwinError, Result};
use crate::fingerprint::extract_features;
use crate::model::ImageRecord;
use rayon::prelude::*;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;
use walkdir::WalkDir;

#[derive(Debug)]
pub struct ScanOutcome {
    pub records: Vec<ImageRecord>,
    pub cache_hits: usize,
    pub computed: usize,
    pub warnings: Vec<String>,
}

#[derive(Debug)]
struct Candidate {
    path: PathBuf,
    file_size: u64,
    modified_secs: u64,
}

pub fn scan_directory(root: &Path, cache_path: &Path) -> Result<ScanOutcome> {
    validate_root(root)?;
    let candidates = discover_images(root);
    let mut cache = FeatureCache::load(cache_path).unwrap_or_default();
    let mut cached = Vec::new();
    let mut pending = Vec::new();

    for candidate in candidates {
        if let Some(record) = cache.get(
            &candidate.path,
            candidate.file_size,
            candidate.modified_secs,
        ) {
            cached.push(record);
        } else {
            pending.push(candidate.path);
        }
    }

    let results: Vec<_> = pending
        .par_iter()
        .map(|path| {
            extract_features(path).map_err(|error| format!("{}: {error}", path.to_string_lossy()))
        })
        .collect();

    let mut warnings = Vec::new();
    let mut computed_records = Vec::new();
    for result in results {
        match result {
            Ok(record) => computed_records.push(record),
            Err(warning) => warnings.push(warning),
        }
    }

    let computed = computed_records.len();
    let cache_hits = cached.len();
    let mut records = cached;
    records.extend(computed_records);
    records.sort_by(|left, right| left.path.cmp(&right.path));

    for record in &records {
        cache.insert(record.clone());
    }
    cache.retain_paths(&records);
    cache.save(cache_path)?;

    Ok(ScanOutcome {
        records,
        cache_hits,
        computed,
        warnings,
    })
}

fn validate_root(root: &Path) -> Result<()> {
    if !root.exists() {
        return Err(PhotoTwinError::MissingDirectory(root.to_path_buf()));
    }
    if !root.is_dir() {
        return Err(PhotoTwinError::NotDirectory(root.to_path_buf()));
    }
    Ok(())
}

fn discover_images(root: &Path) -> Vec<Candidate> {
    let mut images = Vec::new();

    for entry in WalkDir::new(root)
        .follow_links(false)
        .into_iter()
        .filter_entry(|entry| entry.file_name() != ".phototwin-quarantine")
    {
        let Ok(entry) = entry else {
            continue;
        };

        if !entry.file_type().is_file() || !is_supported_image(entry.path()) {
            continue;
        }

        let Ok(metadata) = fs::metadata(entry.path()) else {
            continue;
        };

        let modified_secs = metadata
            .modified()
            .ok()
            .and_then(|value| value.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |duration| duration.as_secs());

        images.push(Candidate {
            path: entry.into_path(),
            file_size: metadata.len(),
            modified_secs,
        });
    }

    images
}

fn is_supported_image(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            matches!(
                extension.to_ascii_lowercase().as_str(),
                "jpg" | "jpeg" | "png" | "webp"
            )
        })
}
