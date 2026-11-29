//! The system clipboard (`KeyboardHandler.getClipboard`/`setClipboard`), as
//! a player's copy and paste reach it: `set` is queued and applied after the
//! call, `get` reads the live clipboard (empty when nothing).

/// The system clipboard's text, the same read Ctrl+V pastes with
/// (`KeyboardHandler.getClipboard`, `ClipboardManager.getContents`): text
/// the player copied in the game or in any other application. Empty when
/// it holds no text or the system clipboard is out of reach. A host without
/// the live lookup answers with the text the game last copied.
pub fn get() -> String {
    crate::wire::lookup(crate::wire::CLIPBOARD_READ, &())
        .unwrap_or_else(|| crate::__host::with(|s| s.snapshot.clipboard.clone()))
}
/// Copies `text` to the system clipboard, as Ctrl+C does (empty text is
/// not copied). Applied after the call; the next call's `get` sees it.
pub fn set(text: &str) {
    if text.is_empty() {
        return;
    }
    let text = text.to_owned();
    crate::__host::with(|s| s.out.push(crate::__host::Output::Clipboard { text }));
}
