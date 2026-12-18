//! Window chrome that only macOS has.

use tauri::{Runtime, WebviewWindowBuilder};

/// Hides the title and lays the title bar over the content on macOS.
/// On Linux it sets the title bar from the config file.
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

    #[cfg(target_os = "linux")]
    fn overlay_title(self) -> Self {
        self.decorations(crate::linux::config::decorations())
    }

    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    fn overlay_title(self) -> Self {
        self
    }
}
