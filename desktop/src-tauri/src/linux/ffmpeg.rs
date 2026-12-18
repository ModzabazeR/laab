//! A clip's size, length and first-frame thumbnail on Linux, from
//! `ffprobe` and `ffmpeg`. If a tool is missing, the clip is still sent,
//! without the facts the tool would give.

use std::path::Path;

use crate::probe::Probe;

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Info {
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub duration_ms: Option<u64>,
}

/// Reads `ffprobe -print_format json` output. Width and height come from
/// the first video stream, swapped when the clip is turned a quarter.
pub fn parse_ffprobe(json: &str) -> Info {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else {
        return Info::default();
    };
    let video = v["streams"]
        .as_array()
        .and_then(|s| s.iter().find(|s| s["codec_type"] == "video"));
    let (mut width, mut height) = match video {
        Some(s) => (
            s["width"].as_u64().and_then(|w| u32::try_from(w).ok()),
            s["height"].as_u64().and_then(|h| u32::try_from(h).ok()),
        ),
        None => (None, None),
    };
    if video.is_some_and(quarter_turn) {
        std::mem::swap(&mut width, &mut height);
    }
    let duration_ms = v["format"]["duration"]
        .as_str()
        .and_then(|d| d.trim().parse::<f64>().ok())
        .and_then(crate::probe::millis);
    Info {
        width,
        height,
        duration_ms,
    }
}

/// True when the stream's rotation is 90 or 270 degrees, either way.
fn quarter_turn(stream: &serde_json::Value) -> bool {
    let from_side_data = stream["side_data_list"]
        .as_array()
        .and_then(|l| l.iter().find_map(|d| d["rotation"].as_f64()));
    let from_tag = || stream["tags"]["rotate"].as_str()?.trim().parse::<f64>().ok();
    from_side_data
        .or_else(from_tag)
        .is_some_and(|r| (r.rem_euclid(180.0) - 90.0).abs() < 0.5)
}

/// Warns once per run that a tool is missing, so a long chat does not
/// fill the log.
fn warn_missing(tool: &str, err: &std::io::Error) {
    static WARNED: std::sync::OnceLock<()> = std::sync::OnceLock::new();
    if err.kind() == std::io::ErrorKind::NotFound && WARNED.set(()).is_ok() {
        tracing::warn!("{tool} not found; clips are sent without size, length or thumbnail");
    }
}

fn probe_args(path: &Path) -> Vec<std::ffi::OsString> {
    let mut a: Vec<std::ffi::OsString> = ["-v", "error", "-print_format", "json", "-show_format", "-show_streams"]
        .iter()
        .map(Into::into)
        .collect();
    a.push(path.into());
    a
}

pub fn video(path: &Path) -> Probe {
    video_with(path, "ffprobe", "ffmpeg")
}

fn video_with(path: &Path, ffprobe: &str, ffmpeg: &str) -> Probe {
    let info = match std::process::Command::new(ffprobe).args(probe_args(path)).output() {
        Ok(out) => parse_ffprobe(&String::from_utf8_lossy(&out.stdout)),
        Err(e) => {
            warn_missing(ffprobe, &e);
            Info::default()
        }
    };
    Probe {
        width: info.width,
        height: info.height,
        duration_ms: info.duration_ms,
        preview: preview(path, ffmpeg),
    }
}

/// First frame as a JPEG, at most `PREVIEW_MAX` pixels on its longer side.
fn preview(path: &Path, ffmpeg: &str) -> Option<Vec<u8>> {
    let max = crate::probe::PREVIEW_MAX;
    let filter =
        format!("scale='if(gt(iw,ih),min({max},iw),-2)':'if(gt(iw,ih),-2,min({max},ih))'");
    let out = std::process::Command::new(ffmpeg)
        .args(["-v", "error", "-i"])
        .arg(path)
        .args(["-frames:v", "1", "-vf", &filter])
        .args(["-f", "image2pipe", "-vcodec", "mjpeg", "-"])
        .output()
        .map_err(|e| warn_missing(ffmpeg, &e))
        .ok()?;
    (out.status.success() && !out.stdout.is_empty()).then_some(out.stdout)
}

/// A clip's length, for audio sent without a thumbnail.
pub async fn duration_ms(path: &Path) -> Option<u64> {
    let out = tokio::process::Command::new("ffprobe")
        .args(probe_args(path))
        .output()
        .await
        .map_err(|e| warn_missing("ffprobe", &e))
        .ok()?;
    parse_ffprobe(&String::from_utf8_lossy(&out.stdout)).duration_ms
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stream(extra: &str) -> String {
        format!(
            r#"{{"streams":[{{"codec_type":"video","width":1920,"height":1080{extra}}}],"format":{{"duration":"12.3456"}}}}"#
        )
    }

    fn dims(i: &Info) -> (Option<u32>, Option<u32>, Option<u64>) {
        (i.width, i.height, i.duration_ms)
    }

    #[test]
    fn plain_video() {
        assert_eq!(
            dims(&parse_ffprobe(&stream(""))),
            (Some(1920), Some(1080), Some(12346))
        );
    }

    #[test]
    fn side_data_rotation_swaps() {
        let j = stream(r#","side_data_list":[{"rotation":-90}]"#);
        assert_eq!(dims(&parse_ffprobe(&j)), (Some(1080), Some(1920), Some(12346)));
    }

    #[test]
    fn rotate_tag_swaps() {
        let j = stream(r#","tags":{"rotate":"270"}"#);
        assert_eq!(dims(&parse_ffprobe(&j)), (Some(1080), Some(1920), Some(12346)));
    }

    #[test]
    fn rotation_180_keeps() {
        let j = stream(r#","side_data_list":[{"rotation":180}]"#);
        assert_eq!(dims(&parse_ffprobe(&j)), (Some(1920), Some(1080), Some(12346)));
    }

    #[test]
    fn audio_only() {
        let j = r#"{"streams":[{"codec_type":"audio"}],"format":{"duration":"3.5"}}"#;
        assert_eq!(dims(&parse_ffprobe(j)), (None, None, Some(3500)));
    }

    #[test]
    fn empty_and_garbage() {
        assert_eq!(parse_ffprobe("{}"), Info::default());
        assert_eq!(parse_ffprobe("not json"), Info::default());
    }

    #[test]
    fn missing_tools_do_not_panic() {
        let p = video_with(
            Path::new("/nonexistent/clip.mp4"),
            "laab-test-no-ffprobe",
            "laab-test-no-ffmpeg",
        );
        assert_eq!(p.width, None);
        assert_eq!(p.preview, None);
    }

    #[test]
    #[ignore = "needs ffmpeg and ffprobe"]
    fn real_clip() {
        let dir = tempfile::tempdir().unwrap();
        let clip = dir.path().join("clip.mp4");
        let st = std::process::Command::new("ffmpeg")
            .args(["-v", "error", "-f", "lavfi", "-i", "testsrc=d=1:s=320x240"])
            .arg(&clip)
            .status()
            .unwrap();
        assert!(st.success());
        let p = video(&clip);
        assert_eq!(p.width, Some(320));
        assert_eq!(p.height, Some(240));
        let d = p.duration_ms.unwrap();
        assert!((900..=1200).contains(&d), "duration {d}");
        assert!(p.preview.is_some_and(|b| b.starts_with(&[0xFF, 0xD8])));
    }
}
