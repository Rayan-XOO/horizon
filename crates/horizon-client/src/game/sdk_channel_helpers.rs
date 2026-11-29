//! Pure channel-name helpers for SDK plugin messages, split out of
//! `sdk_mods.rs` to keep that file under the size limit.

use super::WORK;

/// The mod id of a `mod_id:path` message whose path is `want`, else `None`.
/// The SDK's own world-work/answer protocol rides `horizon:mod_net` on the
/// `sdk_work`/`sdk_answer` paths; a mod's own `mod_id:name` bytes on any other
/// path are not the SDK's and must be handed on, not parsed as a request kind.
pub(super) fn sdk_mod_on_path<'a>(channel: &'a str, want: &str) -> Option<&'a str> {
    let (id, path) = channel.split_once(':')?;
    (path == want).then_some(id)
}

/// The mod id in a `mod_id:path` channel when its path is not the SDK's own
/// `sdk_work`, so the message goes to `Mod::server_plugin_message` instead.
pub(super) fn server_plugin_recipient(channel: &str) -> Option<&str> {
    let (id, path) = channel.split_once(':')?;
    (path != WORK).then_some(id)
}
