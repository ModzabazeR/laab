//! Modal dialogs for the startup path, before the app window opens.
//!
//! Both functions block until the owner answers.

use rfd::{MessageButtons, MessageDialog, MessageDialogResult, MessageLevel};

const QUIT: &str = "ออก";
const START_NEW: &str = "เริ่มใหม่";

/// An error dialog with one OK button.
pub fn alert(message: &str, info: &str) {
    MessageDialog::new()
        .set_level(MessageLevel::Error)
        .set_title(message)
        .set_description(info)
        .set_buttons(MessageButtons::Ok)
        .show();
}

/// A dialog with two buttons: `ออก` (the default, returns `false`) and
/// `เริ่มใหม่` (returns `true`). Closing the dialog counts as `ออก`.
pub fn ask_start_new(title: &str, body: &str) -> bool {
    // rfd puts the second text on the cancel response, which is also the
    // result of closing the window, so the safe answer goes there.
    let answer = MessageDialog::new()
        .set_level(MessageLevel::Warning)
        .set_title(title)
        .set_description(body)
        .set_buttons(MessageButtons::OkCancelCustom(
            START_NEW.to_string(),
            QUIT.to_string(),
        ))
        .show();
    matches!(answer, MessageDialogResult::Custom(ref t) if t == START_NEW)
}
