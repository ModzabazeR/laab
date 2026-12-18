//! Tells the owner of the Linux fork when upstream has a newer release.
//! The Tauri updater never runs on Linux; this command replaces it.

/// True when `tag` (like `v0.5.5`) is a newer version than `current`.
/// A missing part counts as 0. A non-numeric part gives false.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn is_newer(tag: &str, current: &str) -> bool {
    fn parts(v: &str) -> Option<Vec<u64>> {
        let v = v.strip_prefix('v').unwrap_or(v);
        v.split('.').map(|p| p.parse::<u64>().ok()).collect()
    }
    let (Some(mut a), Some(mut b)) = (parts(tag), parts(current)) else {
        return false;
    };
    let n = a.len().max(b.len());
    a.resize(n, 0);
    b.resize(n, 0);
    a > b
}

/// The newest upstream version when it is newer than this build, else None.
#[tauri::command]
pub async fn upstream_release() -> Result<Option<String>, String> {
    #[cfg(target_os = "linux")]
    {
        if !crate::linux::config::get().upstream_notice {
            return Ok(None);
        }
        let resp = reqwest::Client::new()
            .get("https://api.github.com/repos/softnetics/laab/releases/latest")
            .header("User-Agent", "laab-fork")
            .timeout(std::time::Duration::from_secs(10))
            .send()
            .await
            .and_then(|r| r.error_for_status())
            .map_err(|e| e.to_string())?;
        let body: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
        let tag = body["tag_name"].as_str().ok_or("no tag_name in release")?;
        if is_newer(tag, env!("CARGO_PKG_VERSION")) {
            return Ok(Some(tag.strip_prefix('v').unwrap_or(tag).to_string()));
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::is_newer;

    #[test]
    fn compares_versions() {
        assert!(is_newer("v0.5.5", "0.5.4"));
        assert!(is_newer("0.6", "0.5.9"));
        assert!(!is_newer("v0.5.4", "0.5.4"));
        assert!(!is_newer("v0.5.3", "0.5.4"));
        assert!(!is_newer("nightly", "0.5.4"));
        assert!(is_newer("v1.0.0", "0.99.99"));
    }
}
