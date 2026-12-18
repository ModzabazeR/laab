//! Window chrome that only macOS has.

use tauri::{Runtime, WebviewWindowBuilder};

/// Hides the title and lays the title bar over the content on macOS.
/// Other systems keep their own window decorations.
pub trait OverlayTitle {
    fn overlay_title(self) -> Self;
}

impl<'a, R: Runtime, M: tauri::Manager<R>> OverlayTitle for WebviewWindowBuilder<'a, R, M> {
    #[cfg(target_os = "macos")]
    fn overlay_title(self) -> Self {
        self.title_bar_style(tauri::TitleBarStyle::Overlay)
            .hidden_title(true)
    }

    #[cfg(not(target_os = "macos"))]
    fn overlay_title(self) -> Self {
        self
    }
}
