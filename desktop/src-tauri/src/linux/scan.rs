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
        Portal::Done(path) => move_to_temp(&path).await,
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

fn temp_path() -> PathBuf {
    std::env::temp_dir().join(format!("laab-scan-{}.png", crate::state::now_ms() as u64))
}

/// Copy the portal's screenshot into temp and delete the original, so no
/// picture of the screen stays in the owner's folders. `scan()` deletes
/// the temp copy after reading it.
async fn move_to_temp(source: &Path) -> Option<PathBuf> {
    move_file(source, &temp_path()).await
}

async fn move_file(source: &Path, dest: &Path) -> Option<PathBuf> {
    let copied = tokio::fs::copy(source, dest).await;
    if let Err(e) = tokio::fs::remove_file(source).await {
        tracing::warn!("scan: could not delete {}: {e}", source.display());
    }
    match copied {
        Ok(_) => Some(dest.to_path_buf()),
        Err(e) => {
            tracing::warn!("scan: could not copy the screenshot: {e}");
            None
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
    let path = temp_path();
    match Command::new("grim")
        .arg("-g")
        .arg(&geometry)
        .arg(&path)
        .status()
        .await
    {
        Ok(status) if status.success() && path.exists() => Some(path),
        Ok(_) => {
            let _ = std::fs::remove_file(&path);
            None
        }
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

    #[tokio::test]
    async fn moving_a_screenshot_deletes_the_original() {
        let dir = std::env::temp_dir().join(format!("laab-scan-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let source = dir.join("shot.png");
        std::fs::write(&source, b"png").unwrap();
        let moved = move_to_temp(&source).await.unwrap();
        assert!(!source.exists());
        assert!(moved.starts_with(std::env::temp_dir()));
        assert!(moved.file_name().unwrap().to_str().unwrap().starts_with("laab-scan-"));
        assert_eq!(std::fs::read(&moved).unwrap(), b"png");
        let _ = std::fs::remove_file(&moved);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn a_failed_copy_still_deletes_the_original() {
        let dir = std::env::temp_dir().join(format!("laab-scan-test2-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let source = dir.join("shot.png");
        std::fs::write(&source, b"png").unwrap();
        assert_eq!(move_file(&source, &dir.join("no/such/dir.png")).await, None);
        assert!(!source.exists());
        let _ = std::fs::remove_dir_all(&dir);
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
