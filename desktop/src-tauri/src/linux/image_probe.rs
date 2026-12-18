//! A photo's size and thumbnail on Linux, as `probe::image` gives them on
//! macOS.

use std::io::Cursor;
use std::path::Path;

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder, ImageReader, Limits};

use crate::linux::heic;
use crate::probe::{Probe, thumb_side};

/// Size as shown (after EXIF orientation) and a JPEG thumbnail.
pub fn image(path: &Path) -> Probe {
    probe(path).unwrap_or_default()
}

/// Most pixels `image` will decode. Above any phone photo. Larger files
/// are sent without a size or thumbnail, so a hostile header can not make
/// the app allocate gigabytes.
pub const MAX_PIXELS: u64 = 100_000_000;

fn is_heic(data: &[u8], path: &Path) -> bool {
    crate::media::sniff_mime(data, path) == "image/heic"
        || path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("heic") || e.eq_ignore_ascii_case("heif"))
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
    let (w, h) = decoder.dimensions();
    if u64::from(w) * u64::from(h) > MAX_PIXELS {
        tracing::warn!("image: {w}x{h} is over the {MAX_PIXELS} pixel limit");
        return None;
    }
    // `from_decoder` does not check the limits by itself.
    let mut limits = Limits::default();
    limits.reserve(decoder.total_bytes()).ok()?;
    decoder.set_limits(limits).ok()?;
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
    let side = thumb_side(width, height);
    let longer = width.max(height);
    // Shrink first, so the white flattening touches only the thumbnail.
    let img = if side < longer {
        let w = (u64::from(width) * u64::from(side) / u64::from(longer)).max(1) as u32;
        let h = (u64::from(height) * u64::from(side) / u64::from(longer)).max(1) as u32;
        img.resize_exact(w, h, FilterType::Lanczos3)
    } else {
        img
    };
    // Flatten onto white: JPEG has no alpha channel.
    let rgba = img.to_rgba8();
    let mut rgb = image::RgbImage::new(rgba.width(), rgba.height());
    for (src, dst) in rgba.pixels().zip(rgb.pixels_mut()) {
        let a = u32::from(src[3]);
        for i in 0..3 {
            dst[i] = ((u32::from(src[i]) * a + 255 * (255 - a) + 127) / 255) as u8;
        }
    }
    let mut preview = Vec::new();
    JpegEncoder::new_with_quality(&mut preview, (crate::probe::THUMB_QUALITY * 100.0).round() as u8)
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

    #[test]
    fn huge_declared_size_is_rejected() {
        fn chunk(kind: &[u8], body: &[u8]) -> Vec<u8> {
            let mut c = (body.len() as u32).to_be_bytes().to_vec();
            let mut crc = crc32(kind, body).to_be_bytes().to_vec();
            c.extend_from_slice(kind);
            c.extend_from_slice(body);
            c.append(&mut crc);
            c
        }
        // CRC-32 of the chunk type and body.
        fn crc32(kind: &[u8], body: &[u8]) -> u32 {
            let mut crc = !0u32;
            for b in kind.iter().chain(body) {
                crc ^= u32::from(*b);
                for _ in 0..8 {
                    crc = if crc & 1 == 1 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
                }
            }
            !crc
        }
        let mut ihdr = Vec::new();
        ihdr.extend_from_slice(&60000u32.to_be_bytes());
        ihdr.extend_from_slice(&60000u32.to_be_bytes());
        ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
        let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
        png.extend(chunk(b"IHDR", &ihdr));
        png.extend(chunk(b"IDAT", &[0x78, 0x9c, 0x01]));
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("huge.png");
        std::fs::write(&path, png).unwrap();
        let start = std::time::Instant::now();
        assert_eq!(image(&path), Probe::default());
        assert!(start.elapsed() < std::time::Duration::from_secs(2));
    }

    #[test]
    fn heic_extension_is_enough_for_the_heic_path() {
        // PNG bytes under a `.HEIF` name take the HEIC path, which cannot
        // read them. Sniffing alone would have read a PNG.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("x.HEIF");
        std::fs::copy(fixture("transparent.png"), &path).unwrap();
        assert_eq!(image(&path), Probe::default());
    }
}
