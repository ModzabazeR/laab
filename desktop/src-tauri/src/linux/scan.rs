//! QR reading and a screen-region screenshot on Linux, as Vision and
//! `screencapture` give them on macOS.

use std::path::{Path, PathBuf};

use ashpd::desktop::screenshot::Screenshot;
use image::ImageReader;
use tokio::process::Command;

use crate::linux::image_probe::MAX_PIXELS;

/// The text of the first QR code in the image at `path` that decodes to
/// something, or None.
pub fn read_code(path: &Path) -> Option<String> {
    let reader = ImageReader::open(path).ok()?.with_guessed_format().ok()?;
    let (w, h) = reader.into_dimensions().ok()?;
    if u64::from(w) * u64::from(h) > MAX_PIXELS {
        tracing::warn!("scan: {w}x{h} is over the {MAX_PIXELS} pixel limit");
        return None;
    }
    let gray = ImageReader::open(path)
        .ok()?
        .with_guessed_format()
        .ok()?
        .decode()
        .ok()?
        .to_luma8();
    let mut prepared = rqrr::PreparedImage::prepare(gray);
    prepared
        .detect_grids()
        .into_iter()
        .find_map(|grid| grid.decode().ok().map(|(_, text)| text))
        .filter(|text| !text.is_empty())
}

/// Let the user drag over part of the screen. The portal asks first. With
/// no portal, `slurp` and `grim` do it. Cancel gives None.
pub async fn capture_region() -> Option<PathBuf> {
    match portal().await {
        Portal::Done(path) => Some(path),
        Portal::Cancelled => None,
        Portal::Unavailable => slurp_grim().await,
    }
}

enum Portal {
    Done(PathBuf),
    Cancelled,
    Unavailable,
}

async fn portal() -> Portal {
    let response = match Screenshot::request().interactive(true).send().await {
        Ok(request) => request.response(),
        Err(e) => {
            tracing::warn!("scan: screenshot portal: {e}");
            return Portal::Unavailable;
        }
    };
    match response {
        Ok(shot) => match uri_to_path(shot.uri().as_str()) {
            Some(path) => Portal::Done(path),
            None => Portal::Unavailable,
        },
        Err(ashpd::Error::Response(ashpd::desktop::ResponseError::Cancelled)) => {
            Portal::Cancelled
        }
        Err(e) => {
            tracing::warn!("scan: screenshot portal: {e}");
            Portal::Unavailable
        }
    }
}

/// `file:///tmp/a%20b.png` to `/tmp/a b.png`.
fn uri_to_path(uri: &str) -> Option<PathBuf> {
    url::Url::parse(uri).ok()?.to_file_path().ok()
}

async fn slurp_grim() -> Option<PathBuf> {
    let out = match Command::new("slurp").output().await {
        Ok(out) => out,
        Err(e) => {
            tracing::warn!("scan: slurp is not available: {e}");
            return None;
        }
    };
    if !out.status.success() {
        return None;
    }
    let geometry = String::from_utf8(out.stdout).ok()?.trim().to_string();
    if geometry.is_empty() {
        return None;
    }
    let path =
        std::env::temp_dir().join(format!("laab-scan-{}.png", crate::state::now_ms() as u64));
    match Command::new("grim")
        .arg("-g")
        .arg(&geometry)
        .arg(&path)
        .status()
        .await
    {
        Ok(status) if status.success() && path.exists() => Some(path),
        Ok(_) => None,
        Err(e) => {
            tracing::warn!("scan: grim is not available: {e}");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/linux")
            .join(name)
    }

    #[test]
    fn reads_a_qr_code() {
        assert_eq!(
            read_code(&fixture("qr.png")).as_deref(),
            Some("https://line.me/ti/p/test")
        );
    }

    #[test]
    fn a_picture_without_a_code_is_none() {
        assert_eq!(read_code(&fixture("transparent.png")), None);
        assert_eq!(read_code(Path::new("/nonexistent/laab.png")), None);
    }

    #[test]
    fn portal_uri_is_decoded() {
        assert_eq!(
            uri_to_path("file:///tmp/a%20b.png"),
            Some(PathBuf::from("/tmp/a b.png"))
        );
        assert_eq!(uri_to_path("https://x/y.png"), None);
    }
}
