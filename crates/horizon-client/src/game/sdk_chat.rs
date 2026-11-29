//! Chat answer policy for prebuilt SDK mods.
use horizon_client::clipboard::Clipboard;
use horizon_mod_sdk::chat;

/// What `clipboard::get` reports: the live system clipboard a Ctrl+V paste reads (`KeyboardHandler.getClipboard`), not only the text the game itself last copied.
pub(super) fn clipboard_text(clipboard: &mut dyn Clipboard) -> String {
    clipboard.get()
}

/// The answer to `clipboard.set`, applied to the game's own clipboard.
pub(super) fn clipboard_set(clipboard: &mut dyn Clipboard, text: &str) {
    clipboard.set(text);
}

/// The dashed UUID form the game logs for a mod's world work and answers.
pub(super) fn uuid(u: u128) -> String {
    let h = format!("{u:032x}");
    format!(
        "{}-{}-{}-{}-{}",
        &h[0..8],
        &h[8..12],
        &h[12..16],
        &h[16..20],
        &h[20..32]
    )
}

/// One mod's answer to the incoming line: `Send` leaves the shown text alone,
/// `Replace` trims and shows the mod's plain words instead, and `Cancel` or an
/// empty replacement hides the line. False means the line must not be shown.
pub(super) fn apply_chat_answer(
    current: &mut String,
    replaced: &mut bool,
    action: &chat::Action,
) -> bool {
    match action {
        chat::Action::Send => true,
        chat::Action::Cancel => false,
        chat::Action::Replace(text) => {
            let text = text.trim();
            if text.is_empty() {
                return false;
            }
            *current = text.to_owned();
            *replaced = true;
            true
        }
    }
}
