//! Start Laab from the MCP bridge on Linux.

use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};

/// `$HOME/.local/bin/laab`, when it exists and can run.
fn installed() -> Option<PathBuf> {
    let path = PathBuf::from(std::env::var_os("HOME")?).join(".local/bin/laab");
    let meta = std::fs::metadata(&path).ok()?;
    (meta.is_file() && meta.permissions().mode() & 0o111 != 0).then_some(path)
}

/// Start the app, detached: new process group, no stdio, no arguments
/// (never `mcp`). Returns true when the spawn works. The child is not
/// waited on; the bridge exits soon after, so no zombie stays.
pub fn start_app() -> bool {
    let Some(exe) = installed().or_else(|| std::env::current_exe().ok()) else {
        return false;
    };
    Command::new(exe)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .is_ok()
}
