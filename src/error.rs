use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum PhotoTwinError {
    #[error("I/O operation failed: {0}")]
    Io(#[from] std::io::Error),

    #[error("failed to decode image {path}: {source}")]
    Image {
        path: PathBuf,
        #[source]
        source: image::ImageError,
    },

    #[error("failed to read cache: {0}")]
    CacheRead(#[source] serde_json::Error),

    #[error("failed to write cache: {0}")]
    CacheWrite(#[source] serde_json::Error),

    #[error("failed to read operation manifest: {0}")]
    ManifestRead(#[source] serde_json::Error),

    #[error("failed to write operation manifest: {0}")]
    ManifestWrite(#[source] serde_json::Error),

    #[error("directory does not exist: {0}")]
    MissingDirectory(PathBuf),

    #[error("path is not a directory: {0}")]
    NotDirectory(PathBuf),

    #[error("output directory already contains files: {0}")]
    OutputNotEmpty(PathBuf),

    #[error("similar group {requested} does not exist; available groups: {available}")]
    MissingGroup { requested: usize, available: usize },

    #[error("refusing to overwrite existing file: {0}")]
    DestinationExists(PathBuf),

    #[error("cannot restore because quarantined file is missing: {0}")]
    MissingQuarantinedFile(PathBuf),

    #[error("manifest is invalid: {0}")]
    InvalidManifest(String),
}

pub type Result<T> = std::result::Result<T, PhotoTwinError>;
