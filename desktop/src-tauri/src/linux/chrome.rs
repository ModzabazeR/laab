//! Window chrome on Linux: the title bar, which the owner can turn on or off.

use gtk::prelude::*;

use super::config::decorations;

/// Applies the title bar setting to the main window.
pub fn main_window(w: &tauri::WebviewWindow) {
    let _ = w.set_decorations(decorations());
}

/// Gives a window a dark title bar, to match its page. Does nothing when
/// the title bar is off. The style applies to this header bar only, so
/// other windows keep the system theme.
pub fn dark_title_bar(w: &tauri::WebviewWindow) {
    if !decorations() {
        return;
    }
    let window = w.clone();
    let _ = w.run_on_main_thread(move || {
        // Looked up here, so a window closed meanwhile is not touched.
        let Ok(gtk_window) = window.gtk_window() else {
            return;
        };
        let bar = match gtk_window.titlebar() {
            Some(widget) => widget,
            None => {
                let bar = gtk::HeaderBar::new();
                bar.set_show_close_button(true);
                bar.set_title(window.title().ok().as_deref());
                bar.show();
                // A header bar that has its own title stops following the
                // window title, so copy later changes to it. The handler
                // holds the bar weakly and gets the window as an argument.
                let weak = bar.downgrade();
                gtk_window.connect_notify_local(Some("title"), move |win, _| {
                    if let Some(bar) = weak.upgrade() {
                        bar.set_title(win.title().as_deref());
                    }
                });
                gtk_window.set_titlebar(Some(&bar));
                bar.upcast()
            }
        };
        let css = gtk::CssProvider::new();
        if css
            .load_from_data(b"headerbar { background: #1c1c1e; color: #ffffff; border: none; box-shadow: none; }")
            .is_ok()
        {
            bar.style_context()
                .add_provider(&css, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
        }
    });
}
