use crate::error::{PhotoTwinError, Result};
use crate::fingerprint::difference_hash;
use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, GenericImageView};
use std::fs;
use std::fs::File;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

#[derive(Debug)]
pub struct DatasetSummary {
    pub classes: usize,
    pub images: usize,
    pub output: PathBuf,
}

pub fn prepare_dataset(
    source: &Path,
    output: &Path,
    limit: usize,
    min_source_distance: u32,
) -> Result<DatasetSummary> {
    validate_source(source)?;
    validate_output(output)?;

    let mut sources: Vec<_> = WalkDir::new(source)
        .follow_links(false)
        .into_iter()
        .filter_map(std::result::Result::ok)
        .filter(|entry| entry.file_type().is_file() && is_supported(entry.path()))
        .map(walkdir::DirEntry::into_path)
        .collect();
    sources.sort();
    let sources = select_diverse_sources(sources, limit, min_source_distance);
    fs::create_dir_all(output)?;

    let mut generated = 0;
    for (index, source_path) in sources.iter().enumerate() {
        let class_name = format!(
            "class-{:03}-{}",
            index + 1,
            safe_name(
                source_path
                    .file_stem()
                    .and_then(|name| name.to_str())
                    .unwrap_or("image")
            )
        );
        let class_dir = output.join(class_name);
        fs::create_dir_all(&class_dir)?;
        let image = image::open(source_path).map_err(|source| PhotoTwinError::Image {
            path: source_path.clone(),
            source,
        })?;
        generated += write_variants(&image, &class_dir)?;
    }

    Ok(DatasetSummary {
        classes: sources.len(),
        images: generated,
        output: output.to_path_buf(),
    })
}

fn select_diverse_sources(paths: Vec<PathBuf>, limit: usize, min_distance: u32) -> Vec<PathBuf> {
    let mut selected = Vec::<(PathBuf, u64)>::new();
    for path in paths {
        let Ok(image) = image::open(&path) else {
            continue;
        };
        let hash = difference_hash(&image);
        if selected
            .iter()
            .all(|(_, existing)| (hash ^ existing).count_ones() >= min_distance)
        {
            selected.push((path, hash));
            if selected.len() == limit {
                break;
            }
        }
    }
    selected.into_iter().map(|(path, _)| path).collect()
}

fn write_variants(image: &DynamicImage, class_dir: &Path) -> Result<usize> {
    save_image(image, &class_dir.join("original.png"))?;

    let (width, height) = image.dimensions();
    let resized = image.resize_exact(
        (width * 3 / 4).max(1),
        (height * 3 / 4).max(1),
        FilterType::Lanczos3,
    );
    save_image(&resized, &class_dir.join("resized-75.png"))?;

    let compressed_path = class_dir.join("compressed-q45.jpg");
    let file = File::create(&compressed_path)?;
    JpegEncoder::new_with_quality(file, 45)
        .encode_image(image)
        .map_err(|source| PhotoTwinError::Image {
            path: compressed_path,
            source,
        })?;

    save_image(&image.brighten(30), &class_dir.join("brightened.png"))?;

    let crop_x = width / 20;
    let crop_y = height / 20;
    let crop_width = width.saturating_sub(crop_x * 2).max(1);
    let crop_height = height.saturating_sub(crop_y * 2).max(1);
    let cropped = image
        .crop_imm(crop_x, crop_y, crop_width, crop_height)
        .resize_exact(width.max(1), height.max(1), FilterType::Lanczos3);
    save_image(&cropped, &class_dir.join("center-crop-90.png"))?;

    save_image(&image.rotate90(), &class_dir.join("rotated-90.png"))?;
    Ok(6)
}

fn save_image(image: &DynamicImage, path: &Path) -> Result<()> {
    image.save(path).map_err(|source| PhotoTwinError::Image {
        path: path.to_path_buf(),
        source,
    })
}

fn validate_source(source: &Path) -> Result<()> {
    if !source.exists() {
        return Err(PhotoTwinError::MissingDirectory(source.to_path_buf()));
    }
    if !source.is_dir() {
        return Err(PhotoTwinError::NotDirectory(source.to_path_buf()));
    }
    Ok(())
}

fn validate_output(output: &Path) -> Result<()> {
    if output.exists() && fs::read_dir(output)?.next().is_some() {
        return Err(PhotoTwinError::OutputNotEmpty(output.to_path_buf()));
    }
    Ok(())
}

fn is_supported(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            matches!(
                extension.to_ascii_lowercase().as_str(),
                "jpg" | "jpeg" | "png" | "webp"
            )
        })
}

fn safe_name(name: &str) -> String {
    let value: String = name
        .chars()
        .map(|character| {
            if character.is_alphanumeric() {
                character
            } else {
                '_'
            }
        })
        .take(36)
        .collect();
    if value.is_empty() {
        "image".to_owned()
    } else {
        value
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, Rgb};

    #[test]
    fn dataset_contains_six_variants_per_source() {
        let temp = tempfile::tempdir().expect("temporary directory");
        let source = temp.path().join("source");
        let output = temp.path().join("dataset");
        fs::create_dir_all(&source).expect("create source");
        let image = ImageBuffer::from_fn(80, 60, |x, y| {
            Rgb([(x * 3) as u8, (y * 4) as u8, (x + y) as u8])
        });
        image.save(source.join("sample.png")).expect("save image");

        let summary = prepare_dataset(&source, &output, 1, 0).expect("prepare dataset");
        assert_eq!(summary.classes, 1);
        assert_eq!(summary.images, 6);
        assert_eq!(
            WalkDir::new(&output)
                .into_iter()
                .filter_map(std::result::Result::ok)
                .filter(|entry| entry.file_type().is_file())
                .count(),
            6
        );
    }

    #[test]
    fn nonempty_output_is_never_overwritten() {
        let temp = tempfile::tempdir().expect("temporary directory");
        let source = temp.path().join("source");
        let output = temp.path().join("dataset");
        fs::create_dir_all(&source).expect("create source");
        fs::create_dir_all(&output).expect("create output");
        fs::write(output.join("keep.txt"), b"keep").expect("write marker");

        assert!(matches!(
            prepare_dataset(&source, &output, 1, 0),
            Err(PhotoTwinError::OutputNotEmpty(path)) if path == output
        ));
    }

    #[test]
    fn diversity_filter_rejects_near_identical_sources() {
        let temp = tempfile::tempdir().expect("temporary directory");
        let first = temp.path().join("first.png");
        let second = temp.path().join("second.png");
        let image = ImageBuffer::from_fn(80, 60, |x, y| {
            Rgb([(x * 3) as u8, (y * 4) as u8, (x + y) as u8])
        });
        image.save(&first).expect("save first");
        image.save(&second).expect("save second");

        let selected = select_diverse_sources(vec![first, second], 2, 1);
        assert_eq!(selected.len(), 1);
    }
}
