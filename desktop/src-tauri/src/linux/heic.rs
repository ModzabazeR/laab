//! HEIC and HEIF photos, decoded with libheif.

use image::DynamicImage;
use image::codecs::jpeg::JpegEncoder;
use crate::linux::image_probe::MAX_PIXELS;
use libheif_rs::{ColorSpace, HeifContext, LibHeif, RgbChroma};

/// Decode the primary image of a HEIC or HEIF file. libheif already applies
/// the file's rotation and mirroring.
pub fn decode(data: &[u8]) -> Option<DynamicImage> {
    let ctx = HeifContext::read_from_bytes(data).ok()?;
    let handle = ctx.primary_image_handle().ok()?;
    if u64::from(handle.width()) * u64::from(handle.height()) > MAX_PIXELS {
        tracing::warn!(
            "heic: {}x{} is over the {MAX_PIXELS} pixel limit",
            handle.width(),
            handle.height()
        );
        return None;
    }
    let has_alpha = handle.has_alpha_channel();
    let chroma = if has_alpha { RgbChroma::Rgba } else { RgbChroma::Rgb };
    let decoded = LibHeif::new()
        .decode(&handle, ColorSpace::Rgb(chroma), None)
        .ok()?;
    let plane = decoded.planes().interleaved?;
    let (width, height) = (plane.width, plane.height);
    let bytes_per_pixel = if has_alpha { 4 } else { 3 };
    let row = width as usize * bytes_per_pixel;
    // The rows are padded to `stride` bytes; copy them without the padding.
    let mut pixels = Vec::with_capacity(row * height as usize);
    for y in 0..height as usize {
        pixels.extend_from_slice(plane.data.get(y * plane.stride..y * plane.stride + row)?);
    }
    if has_alpha {
        image::RgbaImage::from_raw(width, height, pixels).map(DynamicImage::ImageRgba8)
    } else {
        image::RgbImage::from_raw(width, height, pixels).map(DynamicImage::ImageRgb8)
    }
}

/// A HEIC or HEIF file as a JPEG at quality 90.
pub fn to_jpeg(data: &[u8]) -> Option<Vec<u8>> {
    // JPEG has no alpha channel.
    let rgb = decode(data)?.to_rgb8();
    let mut out = Vec::new();
    JpegEncoder::new_with_quality(&mut out, 90)
        .encode_image(&rgb)
        .ok()?;
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture_bytes() -> Vec<u8> {
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/linux/photo.heic");
        std::fs::read(path).unwrap()
    }

    #[test]
    fn converts_heic_to_jpeg() {
        let jpeg = to_jpeg(&fixture_bytes()).unwrap();
        assert_eq!(&jpeg[..2], &[0xFF, 0xD8]);
    }

    #[test]
    fn rejects_other_data() {
        assert_eq!(to_jpeg(b"not heic"), None);
    }
}
