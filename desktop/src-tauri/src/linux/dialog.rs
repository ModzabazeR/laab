//! Modal dialogs for the startup path, before the app window opens.
//!
//! Both functions run GTK on the calling thread, which must be the main
//! thread (Tauri's setup closure). They block until the owner answers.

use gtk::prelude::*;
use gtk::{ButtonsType, DialogFlags, MessageDialog, MessageType, ResponseType};

/// True when GTK is ready on this (main) thread. Tries `gtk::init` if GTK
/// is not started. False if GTK runs on another thread, because `gtk::init`
/// would panic there.
fn gtk_ready() -> bool {
    if gtk::is_initialized() && !gtk::is_initialized_main_thread() {
        tracing::error!("GTK is initialised on another thread; cannot show a dialog");
        return false;
    }
    gtk::is_initialized_main_thread() || gtk::init().is_ok()
}

/// An error dialog with one OK button. If GTK cannot start, it does nothing
/// (the caller already logs the message).
pub fn alert(message: &str, info: &str) {
    if !gtk_ready() {
        return;
    }
    let dialog = MessageDialog::new(
        None::<&gtk::Window>,
        DialogFlags::MODAL,
        MessageType::Error,
        ButtonsType::Ok,
        message,
    );
    dialog.set_secondary_text(Some(info));
    dialog.run();
    dialog.close();
}

/// A dialog with two buttons: `ออก` (the default, returns `false`) and
/// `เริ่มใหม่` (returns `true`). Closing the window counts as `ออก`. If GTK
/// cannot start, it returns `false`: quitting is the safe answer.
pub fn ask_start_new(title: &str, body: &str) -> bool {
    if !gtk_ready() {
        return false;
    }
    let dialog = MessageDialog::new(
        None::<&gtk::Window>,
        DialogFlags::MODAL,
        MessageType::Warning,
        ButtonsType::None,
        title,
    );
    dialog.set_secondary_text(Some(body));
    dialog.add_button("ออก", ResponseType::Cancel);
    dialog.add_button("เริ่มใหม่", ResponseType::Accept);
    dialog.set_default_response(ResponseType::Cancel);
    let answer = dialog.run();
    dialog.close();
    answer == ResponseType::Accept
}
