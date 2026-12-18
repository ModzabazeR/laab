//! One running copy of LAAB on Linux.
//!
//! A second start hands its arguments to the first copy and exits. The first
//! copy shows its `main` window. The `deep-link` feature of the plugin forwards
//! any `laab://` URL in those arguments to the deep-link `on_open_url` handler.

use tauri::{Manager, Runtime, plugin::TauriPlugin};

/// The single-instance plugin. Register it before every other plugin.
pub fn plugin<R: Runtime>() -> TauriPlugin<R> {
    tauri_plugin_single_instance::init(|app, _args, _cwd| {
        if let Some(w) = app.get_webview_window("main") {
            let _ = w.show();
            let _ = w.unminimize();
            let _ = w.set_focus();
        }
    })
}
