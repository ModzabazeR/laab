//! A photo's size and thumbnail on Linux, as `probe::image` gives them on
//! macOS.

use std::io::Cursor;
use std::path::Path;

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder, ImageReader};

use crate::linux::heic;
use crate::probe::{Probe, thumb_side};

/// Size as shown (after EXIF orientation) and a JPEG thumbnail.
pub fn image(path: &Path) -> Probe {
    probe(path).unwrap_or_default()
}

fn is_heic(data: &[u8], path: &Path) -> bool {
    crate::media::sniff_mime(data, path) == "image/heic"
}

fn open(path: &Path) -> Option<DynamicImage> {
    let data = std::fs::read(path).ok()?;
    if is_heic(&data, path) {
        // libheif has already turned the picture upright.
        return heic::decode(&data);
    }
    let mut decoder = ImageReader::new(Cursor::new(&data))
        .with_guessed_format()
        .ok()?
        .into_decoder()
        .ok()?;
    let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let mut img = DynamicImage::from_decoder(decoder).ok()?;
    img.apply_orientation(orientation);
    Some(img)
}

fn probe(path: &Path) -> Option<Probe> {
    let img = open(path)?;
    let (width, height) = (img.width(), img.height());
    if width == 0 || height == 0 {
        return None;
    }
    // Flatten onto white: JPEG has no alpha channel.
    let rgba = img.to_rgba8();
    let mut rgb = image::RgbImage::new(width, height);
    for (src, dst) in rgba.pixels().zip(rgb.pixels_mut()) {
        let a = u32::from(src[3]);
        for i in 0..3 {
            dst[i] = ((u32::from(src[i]) * a + 255 * (255 - a) + 127) / 255) as u8;
        }
    }
    let side = thumb_side(width, height);
    let longer = width.max(height);
    let rgb = if side < longer {
        let w = (u64::from(width) * u64::from(side) / u64::from(longer)).max(1) as u32;
        let h = (u64::from(height) * u64::from(side) / u64::from(longer)).max(1) as u32;
        image::imageops::resize(&rgb, w, h, FilterType::Lanczos3)
    } else {
        rgb
    };
    let mut preview = Vec::new();
    JpegEncoder::new_with_quality(&mut preview, 80)
        .encode_image(&rgb)
        .ok()?;
    Some(Probe {
        width: Some(width),
        height: Some(height),
        duration_ms: None,
        preview: Some(preview),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::probe::THUMB_PIXELS;
    use std::path::PathBuf;

    fn fixture(name: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/linux")
            .join(name)
    }

    #[test]
    fn exif_rotation_swaps_size() {
        let p = image(&fixture("rotated-6.jpg"));
        assert_eq!((p.width, p.height), (Some(20), Some(40)));
    }

    #[test]
    fn transparent_becomes_white() {
        let p = image(&fixture("transparent.png"));
        let px = image::load_from_memory(&p.preview.unwrap())
            .unwrap()
            .to_rgb8()
            .get_pixel(10, 10)
            .0;
        assert!(px.iter().all(|c| *c > 245));
    }

    #[test]
    fn heic_has_size_and_preview() {
        let p = image(&fixture("photo.heic"));
        assert!(p.width.is_some() && p.preview.is_some());
    }

    #[test]
    fn unreadable_gives_default() {
        assert_eq!(image(Path::new("/nonexistent")), Probe::default());
    }

    #[test]
    fn preview_stays_within_thumb_pixels() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("big.png");
        image::RgbImage::from_pixel(2000, 2000, image::Rgb([200, 30, 30]))
            .save(&path)
            .unwrap();
        let p = image(&path);
        assert_eq!((p.width, p.height), (Some(2000), Some(2000)));
        let thumb = image::load_from_memory(&p.preview.unwrap()).unwrap();
        assert!(u64::from(thumb.width()) * u64::from(thumb.height()) <= THUMB_PIXELS);
    }
}
