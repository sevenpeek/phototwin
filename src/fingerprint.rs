use crate::error::{PhotoTwinError, Result};
use crate::model::ImageRecord;
use image::imageops::FilterType;
use image::{DynamicImage, GenericImageView};
use std::fs;
use std::path::Path;
use std::time::UNIX_EPOCH;

const HISTOGRAM_BINS: usize = 4;

pub fn extract_features(path: &Path) -> Result<ImageRecord> {
    let metadata = fs::metadata(path)?;
    let image = image::open(path).map_err(|source| PhotoTwinError::Image {
        path: path.to_path_buf(),
        source,
    })?;
    let (width, height) = image.dimensions();
    let modified_secs = metadata
        .modified()
        .ok()
        .and_then(|value| value.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |duration| duration.as_secs());

    Ok(ImageRecord {
        path: path.to_path_buf(),
        file_size: metadata.len(),
        modified_secs,
        width,
        height,
        dhash: difference_hash(&image),
        color_histogram: color_histogram(&image),
    })
}

pub fn difference_hash(image: &DynamicImage) -> u64 {
    let gray = image.resize_exact(9, 8, FilterType::Triangle).to_luma8();
    let mut hash = 0_u64;
    let mut bit = 0_u32;

    for y in 0..8 {
        for x in 0..8 {
            if gray.get_pixel(x, y)[0] > gray.get_pixel(x + 1, y)[0] {
                hash |= 1_u64 << bit;
            }
            bit += 1;
        }
    }

    hash
}

pub fn color_histogram(image: &DynamicImage) -> Vec<f32> {
    let rgb = image.resize_exact(64, 64, FilterType::Triangle).to_rgb8();
    let mut histogram = vec![0.0_f32; HISTOGRAM_BINS * 3];

    for pixel in rgb.pixels() {
        for channel in 0..3 {
            let bin = usize::from(pixel[channel]) * HISTOGRAM_BINS / 256;
            histogram[channel * HISTOGRAM_BINS + bin] += 1.0;
        }
    }

    let pixels_per_channel = (rgb.width() * rgb.height()) as f32;
    for value in &mut histogram {
        *value /= pixels_per_channel;
    }
    histogram
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, Luma, Rgb};

    #[test]
    fn identical_images_have_identical_hashes() {
        let image = DynamicImage::ImageRgb8(ImageBuffer::from_fn(32, 32, |x, y| {
            Rgb([(x * 7) as u8, (y * 5) as u8, 90])
        }));
        assert_eq!(difference_hash(&image), difference_hash(&image));
    }

    #[test]
    fn horizontal_gradient_produces_stable_hash() {
        let image = DynamicImage::ImageLuma8(ImageBuffer::from_fn(90, 80, |x, _| {
            Luma([(x * 255 / 89) as u8])
        }));
        let resized = image.resize_exact(180, 160, FilterType::Nearest);
        assert_eq!(difference_hash(&image), difference_hash(&resized));
    }

    #[test]
    fn histogram_is_normalized_per_channel() {
        let image = DynamicImage::new_rgb8(16, 16);
        let histogram = color_histogram(&image);
        for channel in 0..3 {
            let start = channel * HISTOGRAM_BINS;
            let sum: f32 = histogram[start..start + HISTOGRAM_BINS].iter().sum();
            assert!((sum - 1.0).abs() < 0.0001);
        }
    }
}
