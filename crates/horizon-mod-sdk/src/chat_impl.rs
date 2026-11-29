//! The message a mod sends as the player, moved here to keep `lib.rs` small.

/// Opens the chat box with `text` already typed in and the cursor at its end,
/// as the T and / keys do. Nothing is sent: the player finishes the line, then
/// sends it or presses Escape. Applied after the call; a window that has no
/// player or already has another screen open keeps its screen.
pub fn open(text: &str) {
    let text = text.to_owned();
    crate::__host::with(|s| s.out.push(crate::__host::Output::OpenChat { text }));
}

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

/// A system chat line for every connected player, as the server sends one
/// through its broadcast hooks. False in a player window or when the text is
/// longer than the system chat packet allows, counted in UTF-16 units.
pub fn broadcast(text: &str) -> bool {
    if !crate::net::server_mode() || !crate::net::server_text_fits(text) {
        return false;
    }
    let text = text.to_owned();
    crate::__host::with(|s| {
        s.out.push(crate::__host::Output::ServerBroadcast(text));
        true
    })
}

/// A plain chat line as a connected player, as the server's
/// `native_chat_as` sends it: unsigned and named as that player is shown, to
/// every player who shows chat. `player` is the UUID from
/// `net::server_players()`. False in a player window or when the text is
/// longer than the system chat packet allows, counted in UTF-16 units. The
/// host drops the line if that player is no longer on.
pub fn as_player(player: u128, text: &str) -> bool {
    if !crate::net::server_mode() || !crate::net::server_text_fits(text) {
        return false;
    }
    crate::__host::with(|s| {
        s.out
            .push(crate::__host::Output::ServerChatAs(player, text.to_owned()));
        true
    })
}
