//! Desktop notifications and the unread count on Linux.
//!
//! Both use one shared D-Bus connection to the session bus. A single worker
//! thread owns it and does every call, so no caller ever blocks.
//! Notifications use the freedesktop notification service. One listener
//! thread reads its `ActionInvoked` and `NotificationClosed` signals on the
//! same connection, because a server may send them only to the sender.
//! The unread count uses the Unity launcher entry signal, which docks and
//! panels read to show a badge.

use std::collections::HashMap;
use std::sync::mpsc::{channel, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use tauri::{Emitter, Manager};

const LAUNCHER_PATH: &str = "/com/canonical/unity/launcherentry/laab";
const LAUNCHER_URI: &str = "application://laab.desktop";

const NOTIFY_DEST: &str = "org.freedesktop.Notifications";
const NOTIFY_PATH: &str = "/org/freedesktop/Notifications";
const NOTIFY_IFACE: &str = "org.freedesktop.Notifications";

/// A live notification is forgotten after this long, even if the server
/// never sends `NotificationClosed`.
const MAX_AGE: Duration = Duration::from_secs(6 * 60 * 60);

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

/// Live notifications: server id to (chat id, time shown).
type Live = HashMap<u32, (String, Instant)>;

/// Drop the entries older than `MAX_AGE` at `now`.
fn prune(live: &mut Live, now: Instant) {
    live.retain(|_, (_, shown)| now.saturating_duration_since(*shown) < MAX_AGE);
}

fn live() -> &'static Mutex<Live> {
    static LIVE: OnceLock<Mutex<Live>> = OnceLock::new();
    LIVE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// The app, for the listener thread. Set by the first `post`.
static APP: OnceLock<tauri::AppHandle> = OnceLock::new();

/// One unit of work for the D-Bus worker.
enum Job {
    Notify { title: String, body: String, chat_id: String },
    Badge(Option<String>),
}

/// Send a job to the D-Bus worker, starting it on first use.
fn submit(job: Job) {
    static TX: OnceLock<Mutex<Sender<Job>>> = OnceLock::new();
    let tx = TX.get_or_init(|| {
        let (tx, rx) = channel::<Job>();
        std::thread::spawn(move || {
            let mut conn: Option<zbus::blocking::Connection> = None;
            let mut warned = false;
            while let Ok(job) = rx.recv() {
                if conn.is_none() {
                    match zbus::blocking::Connection::session() {
                        Ok(c) => {
                            listen(c.clone());
                            conn = Some(c);
                        }
                        Err(e) => {
                            if !warned {
                                tracing::warn!("session bus unavailable: {e}");
                                warned = true;
                            }
                            continue;
                        }
                    }
                }
                let c = conn.as_ref().unwrap();
                let result = match job {
                    Job::Notify { title, body, chat_id } => notify(c, &title, &body, chat_id),
                    Job::Badge(label) => send_badge(c, label.as_deref()),
                };
                if let Err(e) = result {
                    tracing::warn!("D-Bus call failed: {e}");
                    // A reply with an error leaves the connection usable.
                    // Any other error means the connection is broken.
                    if !matches!(e, zbus::Error::MethodError(..) | zbus::Error::FDO(_)) {
                        if let Some(old) = conn.take() {
                            // Closing ends the old listener thread too.
                            let _ = old.close();
                        }
                    }
                }
            }
        });
        Mutex::new(tx)
    });
    let _ = tx.lock().map(|t| t.send(job));
}

/// Whether the server lists the `actions` capability.
/// Only a successful answer is kept; a failure is retried on the next call.
fn server_has_actions(conn: &zbus::blocking::Connection) -> bool {
    static HAS: Mutex<Option<bool>> = Mutex::new(None);
    let mut cached = HAS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(has) = *cached {
        return has;
    }
    let caps = conn
        .call_method(Some(NOTIFY_DEST), NOTIFY_PATH, Some(NOTIFY_IFACE), "GetCapabilities", &())
        .and_then(|reply| reply.body().deserialize::<Vec<String>>());
    match caps {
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

/// Show one notification and remember its chat if it can be clicked.
fn notify(
    conn: &zbus::blocking::Connection,
    title: &str,
    body: &str,
    chat_id: String,
) -> zbus::Result<()> {
    let actions_ok = server_has_actions(conn);
    let actions: Vec<&str> = if actions_ok { vec!["default", "เปิด"] } else { Vec::new() };
    let mut hints: HashMap<&str, zbus::zvariant::Value> = HashMap::new();
    hints.insert("sound-name", zbus::zvariant::Value::from("message-new-instant"));
    hints.insert("desktop-entry", zbus::zvariant::Value::from("laab"));
    let reply = conn.call_method(
        Some(NOTIFY_DEST),
        NOTIFY_PATH,
        Some(NOTIFY_IFACE),
        "Notify",
        &("Laab", 0u32, "laab", title, body, actions, hints, -1i32),
    )?;
    let id: u32 = reply.body().deserialize()?;
    if actions_ok {
        let now = Instant::now();
        let mut live = live().lock().unwrap_or_else(|e| e.into_inner());
        prune(&mut live, now);
        live.insert(id, (chat_id, now));
    }
    Ok(())
}

/// Send the unread count to the launcher entry.
fn send_badge(conn: &zbus::blocking::Connection, label: Option<&str>) -> zbus::Result<()> {
    let (n, visible) = launcher_props(label);
    let mut props = HashMap::new();
    props.insert("count", zbus::zvariant::Value::from(n));
    props.insert("count-visible", zbus::zvariant::Value::from(visible));
    conn.emit_signal(
        None::<&str>,
        LAUNCHER_PATH,
        "com.canonical.Unity.LauncherEntry",
        "Update",
        &(LAUNCHER_URI, props),
    )
}

/// Read the notification signals on `conn` until it closes.
fn listen(conn: zbus::blocking::Connection) {
    std::thread::spawn(move || {
        let rule = zbus::MatchRule::builder()
            .msg_type(zbus::message::Type::Signal)
            .interface(NOTIFY_IFACE)
            .and_then(|b| b.path(NOTIFY_PATH))
            .map(|b| b.build());
        let iter = rule.and_then(|rule| {
            zbus::blocking::MessageIterator::for_match_rule(rule, &conn, Some(64))
        });
        let iter = match iter {
            Ok(iter) => iter,
            Err(e) => {
                tracing::warn!("notification clicks unavailable: {e}");
                return;
            }
        };
        for msg in iter {
            let Ok(msg) = msg else { continue };
            let header = msg.header();
            match header.member().map(|m| m.as_str()) {
                Some("ActionInvoked") => {
                    let Ok((id, key)) = msg.body().deserialize::<(u32, String)>() else {
                        continue;
                    };
                    if key != "default" {
                        continue;
                    }
                    let entry = live().lock().unwrap_or_else(|e| e.into_inner()).remove(&id);
                    if let (Some((chat_id, _)), Some(app)) = (entry, APP.get()) {
                        open_chat(app, &chat_id);
                    }
                }
                Some("NotificationClosed") => {
                    if let Ok((id, _reason)) = msg.body().deserialize::<(u32, u32)>() {
                        live().lock().unwrap_or_else(|e| e.into_inner()).remove(&id);
                    }
                }
                _ => {}
            }
        }
    });
}

/// Clicking a notification opens its chat.
fn open_chat(app: &tauri::AppHandle, chat_id: &str) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
    let _ = app.emit("open-chat", serde_json::json!({ "chatId": chat_id }));
}

/// Show a notification. Never blocks the caller: the D-Bus worker sends it.
pub fn post(
    app: tauri::AppHandle,
    title: String,
    subtitle: Option<String>,
    text: String,
    chat_id: String,
) {
    let _ = APP.set(app);
    let body = body(subtitle.as_deref(), &text);
    submit(Job::Notify { title, body, chat_id });
}

/// Send the unread count to the launcher entry. Never blocks the caller.
pub fn badge(count: Option<String>) {
    submit(Job::Badge(count));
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

    #[test]
    fn prune_drops_entries_older_than_six_hours() {
        let t0 = Instant::now();
        let mut live = Live::new();
        live.insert(1, ("old".into(), t0));
        live.insert(2, ("fresh".into(), t0 + Duration::from_secs(2 * 60 * 60)));
        live.insert(3, ("edge".into(), t0 + Duration::from_secs(60)));
        prune(&mut live, t0 + MAX_AGE + Duration::from_secs(1));
        assert!(!live.contains_key(&1));
        assert!(live.contains_key(&2));
        assert!(live.contains_key(&3));
        prune(&mut live, t0);
        assert_eq!(live.len(), 2, "an entry newer than now stays");
    }
}
