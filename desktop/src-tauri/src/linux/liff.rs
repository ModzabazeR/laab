//! LIFF windows on Linux: a header bar with back, forward, reload and pin
//! buttons, and window screenshots.
//!
//! GTK objects belong to the main thread. Every function here that touches
//! them runs there.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gtk::prelude::*;
use tauri::{AppHandle, Manager, WebviewWindow};
use webkit2gtk::WebViewExt;

use crate::liff_devtools::Nav;

thread_local! {
    /// Each LIFF window's back and forward buttons, by window label. Main
    /// thread only, like the buttons.
    static NAV_BUTTONS: RefCell<HashMap<String, (gtk::Button, gtk::Button)>> = Default::default();
}

fn nav_button(icon: &str, tip: &str, app: &AppHandle, label: &str, nav: Nav) -> gtk::Button {
    let button = gtk::Button::from_icon_name(Some(icon), gtk::IconSize::Button);
    button.set_tooltip_text(Some(tip));
    let (app, label) = (app.clone(), label.to_string());
    button.connect_clicked(move |_| {
        let _ = crate::liff_devtools::navigate(&app, &label, nav);
    });
    button
}

/// Adds the header bar to a LIFF window. The bar shows in every title bar
/// mode, so the window is made decorated.
pub fn add(window: &WebviewWindow) {
    let (app, label) = (window.app_handle().clone(), window.label().to_string());
    let win = window.clone();
    let _ = window.run_on_main_thread(move || {
        let Ok(gtk_window) = win.gtk_window() else {
            return;
        };
        let bar = gtk::HeaderBar::new();
        bar.set_show_close_button(true);
        bar.set_title(win.title().ok().as_deref());

        let back = nav_button("go-previous-symbolic", "ย้อนกลับ", &app, &label, Nav::Back);
        let forward = nav_button("go-next-symbolic", "ไปข้างหน้า", &app, &label, Nav::Forward);
        // A new window has nowhere to go back or forward to yet.
        back.set_sensitive(false);
        forward.set_sensitive(false);
        bar.pack_start(&back);
        bar.pack_start(&forward);

        let pin = gtk::ToggleButton::new();
        pin.set_image(Some(&gtk::Image::from_icon_name(
            Some("view-pin-symbolic"),
            gtk::IconSize::Button,
        )));
        pin.set_tooltip_text(Some("ปักหมุดให้อยู่บนสุด"));
        {
            let (app, label) = (app.clone(), label.clone());
            pin.connect_toggled(move |pin| {
                let on = pin.is_active();
                let tip = if on { "เลิกปักหมุดให้อยู่บนสุด" } else { "ปักหมุดให้อยู่บนสุด" };
                pin.set_tooltip_text(Some(tip));
                if let Some(w) = app.get_webview_window(&label) {
                    let _ = w.set_always_on_top(on);
                }
            });
        }
        let reload = nav_button("view-refresh-symbolic", "รีโหลด", &app, &label, Nav::Reload);
        bar.pack_end(&reload);
        bar.pack_end(&pin);

        // The header bar follows the window title until it has its own, so
        // copy later changes to it. The handler holds the bar weakly.
        let weak = bar.downgrade();
        gtk_window.connect_notify_local(Some("title"), move |win, _| {
            if let Some(bar) = weak.upgrade() {
                bar.set_title(win.title().as_deref());
            }
        });

        // A client-side title bar needs a decorated window.
        gtk_window.set_decorated(true);
        gtk_window.set_titlebar(Some(&bar));
        bar.show_all();
        NAV_BUTTONS.with(|all| {
            all.borrow_mut().insert(label, (back, forward));
        });
    });
}

/// Enables back and forward only when the page history has somewhere to go.
pub fn refresh(window: &WebviewWindow) {
    let label = window.label().to_string();
    // `with_webview` runs on the main thread.
    let _ = window.with_webview(move |webview| {
        let view = webview.inner();
        let (back, forward) = (view.can_go_back(), view.can_go_forward());
        NAV_BUTTONS.with(|all| {
            if let Some((b, f)) = all.borrow().get(&label) {
                b.set_sensitive(back);
                f.set_sensitive(forward);
            }
        });
    });
}

/// Drops a closed window's buttons.
pub fn forget(app: &AppHandle, label: &str) {
    let label = label.to_string();
    let _ = app.run_on_main_thread(move || {
        NAV_BUTTONS.with(|all| {
            all.borrow_mut().remove(&label);
        });
    });
}

/// A PNG of what the window shows.
pub async fn screenshot(w: &WebviewWindow) -> Result<Vec<u8>, String> {
    const FAILED: &str = "couldn't take a screenshot of the LIFF window";
    let (tx, rx) = tokio::sync::oneshot::channel::<Option<Vec<u8>>>();
    let tx = Arc::new(Mutex::new(Some(tx)));
    w.with_webview(move |pv| {
        let tx = tx.clone();
        pv.inner().snapshot(
            webkit2gtk::SnapshotRegion::Visible,
            webkit2gtk::SnapshotOptions::NONE,
            None::<&gtk::gio::Cancellable>,
            move |result| {
                let png = result.ok().and_then(|surface| {
                    let image = gtk::cairo::ImageSurface::try_from(surface).ok()?;
                    let mut out = Vec::new();
                    image.write_to_png(&mut out).ok()?;
                    Some(out)
                });
                if let Some(tx) = tx.lock().unwrap().take() {
                    let _ = tx.send(png);
                }
            },
        );
    })
    .map_err(|e| e.to_string())?;
    match tokio::time::timeout(Duration::from_secs(10), rx).await {
        Ok(Ok(Some(png))) => Ok(png),
        _ => Err(FAILED.into()),
    }
}
