//! The message a mod sends as the player, moved here to keep `lib.rs` small.

/// A message to the server's players, aimed at the whole line's display
/// (`/tellraw` and `/msg <target>`; Bukkit's broadcastMessage and PMs), as the
/// local player has the right to send them: a line starting with `/` runs as a
/// command, any other is said as the player says it (the server's mods and
/// filter hear it). `target`: a player's name sends the same words to that
/// player only. False when the empty text, an empty target, no server behind
/// the player, or a connection still joining or reconfiguring: use
/// `chat::client` for lines only they see. True when accepted.
pub fn tell(target: Option<&str>, text: &str) -> bool {
    let text = text.trim();
    if text.is_empty() {
        return false;
    }
    if let Some(target) = target
        && target.is_empty()
    {
        return false;
    }
    if !crate::net::serverbound_ready() {
        return false;
    }
    let has_server = crate::net::send_state().map_or_else(
        || crate::__host::with(|s| s.snapshot.server != crate::Server::None),
        |state| state.server != crate::Server::None,
    );
    if !has_server {
        return false;
    }
    let target = target.map(str::to_owned);
    let text = text.to_owned();
    crate::__host::with(|s| {
        s.out.push(crate::__host::Output::Tell { target, text });
        true
    })
}
