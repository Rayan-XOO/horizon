//! Chat answer policy for prebuilt SDK mods.
use horizon_mod_sdk::chat;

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
