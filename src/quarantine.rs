use crate::cluster::Analysis;
use crate::error::{PhotoTwinError, Result};
use crate::model::{ImageRecord, recommended_index};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug)]
pub struct QuarantinePlan {
    pub group_number: usize,
    pub kept: PathBuf,
    pub moves: Vec<PlannedMove>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlannedMove {
    pub original: PathBuf,
    pub quarantined: PathBuf,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct QuarantineManifest {
    pub version: u32,
    pub created_millis: u128,
    pub restored: bool,
    pub moves: Vec<PlannedMove>,
}

pub fn build_plan(
    root: &Path,
    vault: &Path,
    group_number: usize,
    records: &[ImageRecord],
    analysis: &Analysis,
) -> Result<QuarantinePlan> {
    let group = analysis.groups.get(group_number.saturating_sub(1)).ok_or(
        PhotoTwinError::MissingGroup {
            requested: group_number,
            available: analysis.groups.len(),
        },
    )?;
    let kept_index = recommended_index(group, records)
        .ok_or_else(|| PhotoTwinError::InvalidManifest("empty similar group".to_owned()))?;
    let root = fs::canonicalize(root)?;
    let transaction = transaction_id();
    let transaction_dir = vault.join(&transaction);
    let mut moves = Vec::new();

    for &index in group {
        if index == kept_index {
            continue;
        }
        let original = fs::canonicalize(&records[index].path)?;
        let relative = original
            .strip_prefix(&root)
            .map_err(|_| {
                PhotoTwinError::InvalidManifest(format!(
                    "{} is outside scan root {}",
                    original.display(),
                    root.display()
                ))
            })?
            .to_path_buf();
        moves.push(PlannedMove {
            original,
            quarantined: transaction_dir.join(relative),
        });
    }

    Ok(QuarantinePlan {
        group_number,
        kept: fs::canonicalize(&records[kept_index].path)?,
        moves,
    })
}

pub fn execute_plan(plan: &QuarantinePlan, vault: &Path) -> Result<PathBuf> {
    for item in &plan.moves {
        if item.quarantined.exists() {
            return Err(PhotoTwinError::DestinationExists(item.quarantined.clone()));
        }
    }

    let created_millis = now_millis();
    let manifest_path = vault.join(format!("manifest-{created_millis}.json"));
    let mut manifest = QuarantineManifest {
        version: 1,
        created_millis,
        restored: false,
        moves: Vec::new(),
    };
    save_manifest(&manifest_path, &manifest)?;

    for item in &plan.moves {
        if let Some(parent) = item.quarantined.parent() {
            fs::create_dir_all(parent)?;
        }
        if let Err(error) = move_file(&item.original, &item.quarantined) {
            rollback(&manifest.moves);
            let _ = fs::remove_file(&manifest_path);
            return Err(error);
        }
        manifest.moves.push(item.clone());
        if let Err(error) = save_manifest(&manifest_path, &manifest) {
            rollback(&manifest.moves);
            let _ = fs::remove_file(&manifest_path);
            return Err(error);
        }
    }

    Ok(manifest_path)
}

pub fn restore(manifest_path: &Path) -> Result<usize> {
    let contents = fs::read_to_string(manifest_path)?;
    let mut manifest: QuarantineManifest =
        serde_json::from_str(&contents).map_err(PhotoTwinError::ManifestRead)?;
    if manifest.restored {
        return Err(PhotoTwinError::InvalidManifest(
            "this manifest has already been restored".to_owned(),
        ));
    }

    for item in &manifest.moves {
        if !item.quarantined.exists() {
            return Err(PhotoTwinError::MissingQuarantinedFile(
                item.quarantined.clone(),
            ));
        }
        if item.original.exists() {
            return Err(PhotoTwinError::DestinationExists(item.original.clone()));
        }
    }

    let mut restored = Vec::new();
    for item in manifest.moves.iter().rev() {
        if let Some(parent) = item.original.parent() {
            fs::create_dir_all(parent)?;
        }
        if let Err(error) = move_file(&item.quarantined, &item.original) {
            rollback_restore(&restored);
            return Err(error);
        }
        restored.push(item.clone());
    }

    manifest.restored = true;
    if let Err(error) = save_manifest(manifest_path, &manifest) {
        rollback_restore(&restored);
        return Err(error);
    }
    Ok(restored.len())
}

fn save_manifest(path: &Path, manifest: &QuarantineManifest) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string_pretty(manifest).map_err(PhotoTwinError::ManifestWrite)?;
    fs::write(path, json)?;
    Ok(())
}

fn move_file(source: &Path, destination: &Path) -> Result<()> {
    match fs::rename(source, destination) {
        Ok(()) => Ok(()),
        Err(_) => {
            fs::copy(source, destination)?;
            if let Err(error) = fs::remove_file(source) {
                let _ = fs::remove_file(destination);
                return Err(error.into());
            }
            Ok(())
        }
    }
}

fn rollback(moves: &[PlannedMove]) {
    for item in moves.iter().rev() {
        if item.quarantined.exists() && !item.original.exists() {
            if let Some(parent) = item.original.parent() {
                let _ = fs::create_dir_all(parent);
            }
            let _ = move_file(&item.quarantined, &item.original);
        }
    }
}

fn rollback_restore(moves: &[PlannedMove]) {
    for item in moves.iter().rev() {
        if item.original.exists() && !item.quarantined.exists() {
            if let Some(parent) = item.quarantined.parent() {
                let _ = fs::create_dir_all(parent);
            }
            let _ = move_file(&item.original, &item.quarantined);
        }
    }
}

fn transaction_id() -> String {
    format!("group-{}", now_millis())
}

fn now_millis() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_millis())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cluster::Analysis;
    use crate::model::ImageRecord;

    fn record(path: PathBuf, width: u32, height: u32) -> ImageRecord {
        ImageRecord {
            path,
            file_size: 4,
            modified_secs: 0,
            width,
            height,
            dhash: 0,
            color_histogram: vec![0.25; 12],
        }
    }

    #[test]
    fn quarantine_and_restore_round_trip() {
        let temp = tempfile::tempdir().expect("temporary directory");
        let root = temp.path().join("photos");
        let vault = root.join(".phototwin-quarantine");
        fs::create_dir_all(&root).expect("create photos");
        let small = root.join("small.jpg");
        let large = root.join("large.jpg");
        fs::write(&small, b"tiny").expect("write small");
        fs::write(&large, b"best").expect("write large");
        let records = vec![
            record(small.clone(), 100, 100),
            record(large.clone(), 1000, 1000),
        ];
        let analysis = Analysis {
            groups: vec![vec![0, 1]],
            pairs: Vec::new(),
            comparisons: 1,
            possible_pairs: 1,
        };

        let plan =
            build_plan(&root, &vault, 1, &records, &analysis).expect("build quarantine plan");
        assert_eq!(
            plan.kept,
            fs::canonicalize(&large).expect("canonical large")
        );
        assert_eq!(plan.moves.len(), 1);

        let manifest = execute_plan(&plan, &vault).expect("execute quarantine");
        assert!(!small.exists());
        assert!(plan.moves[0].quarantined.exists());

        assert_eq!(restore(&manifest).expect("restore files"), 1);
        assert!(small.exists());
        assert!(!plan.moves[0].quarantined.exists());
    }

    #[test]
    fn restore_refuses_to_overwrite_original_path() {
        let temp = tempfile::tempdir().expect("temporary directory");
        let original = temp.path().join("original.jpg");
        let quarantined = temp.path().join("vault").join("original.jpg");
        fs::create_dir_all(quarantined.parent().expect("vault parent")).expect("create vault");
        fs::write(&original, b"new").expect("write original");
        fs::write(&quarantined, b"old").expect("write quarantined");
        let manifest_path = temp.path().join("manifest.json");
        save_manifest(
            &manifest_path,
            &QuarantineManifest {
                version: 1,
                created_millis: 1,
                restored: false,
                moves: vec![PlannedMove {
                    original: original.clone(),
                    quarantined,
                }],
            },
        )
        .expect("write manifest");

        let error = restore(&manifest_path).expect_err("restore must fail");
        assert!(matches!(
            error,
            PhotoTwinError::DestinationExists(path) if path == original
        ));
    }
}
