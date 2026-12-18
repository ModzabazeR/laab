//! Desktop notifications and the unread count on Linux.
//!
//! Notifications use the freedesktop notification service through
//! `notify-rust`. The unread count uses the Unity launcher entry signal,
//! which docks and panels read to show a badge.

use std::sync::mpsc::{channel, Sender};
use std::sync::{Mutex, OnceLock};

use tauri::{Emitter, Manager};

const LAUNCHER_PATH: &str = "/com/canonical/unity/launcherentry/laab";
const LAUNCHER_URI: &str = "application://laab.desktop";

/// The notification body: the subtitle on its own line above the text.
pub fn body(subtitle: Option<&str>, text: &str) -> String {
    match subtitle {
        Some(s) if !s.is_empty() => format!("{s}\n{text}"),
        _ => text.to_string(),
    }
}

/// The count and visibility the launcher entry gets for a badge label.
/// The label "99+" sends 99; the label is for display only.
pub fn launcher_props(count: Option<&str>) -> (i64, bool) {
    match count {
        None => (0, false),
        Some(label) => {
            let digits: String = label.chars().take_while(|c| c.is_ascii_digit()).collect();
            (digits.parse().unwrap_or(0), true)
        }
    }
}

/// Whether the server lists the `actions` capability.
/// Only a successful answer is kept; a failure is retried on the next call.
fn server_has_actions() -> bool {
    static HAS: Mutex<Option<bool>> = Mutex::new(None);
    let mut cached = HAS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(has) = *cached {
        return has;
    }
    match notify_rust::get_capabilities() {
        Ok(caps) => {
            let has = caps.iter().any(|c| c == "actions");
            *cached = Some(has);
            has
        }
        Err(e) => {
            tracing::debug!("notification capabilities unavailable: {e}");
            false
        }
    }
}

/// Show a notification. Never blocks the caller: the work runs on its own thread.
pub fn post(
    app: tauri::AppHandle,
    title: String,
    subtitle: Option<String>,
    text: String,
    chat_id: String,
) {
    std::thread::spawn(move || {
        let mut n = notify_rust::Notification::new();
        n.appname("Laab")
            .icon("laab")
            .summary(&title)
            .body(&body(subtitle.as_deref(), &text))
            .sound_name("message-new-instant");
        let actions = server_has_actions();
        if actions {
            n.action("default", "เปิด");
        }
        let handle = match n.show() {
            Ok(h) => h,
            Err(e) => {
                tracing::warn!("notification failed: {e}");
                return;
            }
        };
        if !actions {
            return;
        }
        // Clicking the notification opens its chat.
        handle.wait_for_action(|action| {
            if action == "default" {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.show();
                    let _ = w.set_focus();
                }
                let _ = app.emit("open-chat", serde_json::json!({ "chatId": chat_id }));
            }
        });
    });
}

/// Send the unread count to the launcher entry. Never blocks the caller.
pub fn badge(count: Option<String>) {
    static TX: OnceLock<Mutex<Sender<Option<String>>>> = OnceLock::new();
    let tx = TX.get_or_init(|| {
        let (tx, rx) = channel::<Option<String>>();
        std::thread::spawn(move || {
            let mut conn: Option<zbus::blocking::Connection> = None;
            let mut warned = false;
            while let Ok(label) = rx.recv() {
                if conn.is_none() {
                    match zbus::blocking::Connection::session() {
                        Ok(c) => conn = Some(c),
                        Err(e) => {
                            if !warned {
                                tracing::warn!("unread count unavailable: {e}");
                                warned = true;
                            }
                            continue;
                        }
                    }
                }
                let (n, visible) = launcher_props(label.as_deref());
                let mut props = std::collections::HashMap::new();
                props.insert("count", zbus::zvariant::Value::from(n));
                props.insert("count-visible", zbus::zvariant::Value::from(visible));
                let sent = conn.as_ref().unwrap().emit_signal(
                    None::<&str>,
                    LAUNCHER_PATH,
                    "com.canonical.Unity.LauncherEntry",
                    "Update",
                    &(LAUNCHER_URI, props),
                );
                if let Err(e) = sent {
                    if !warned {
                        tracing::warn!("unread count signal failed: {e}");
                        warned = true;
                    }
                    conn = None;
                }
            }
        });
        Mutex::new(tx)
    });
    let _ = tx.lock().map(|t| t.send(count));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn body_joins_subtitle_and_text() {
        assert_eq!(body(Some("ก"), "ข"), "ก\nข");
        assert_eq!(body(Some(""), "ข"), "ข");
        assert_eq!(body(None, "ข"), "ข");
    }

    #[test]
    fn launcher_props_reads_the_count() {
        assert_eq!(launcher_props(None), (0, false));
        assert_eq!(launcher_props(Some("3")), (3, true));
        assert_eq!(launcher_props(Some("99+")), (99, true));
    }
}
