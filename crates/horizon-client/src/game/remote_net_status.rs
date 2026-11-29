use std::collections::HashMap;

use horizon_protocol::entity_data::Value;

use super::Tracked;

/// The tracked entities as `net::entities` reads them: id, type, the
/// position the server last sent and the custom name it set, sorted by id so
/// a mod's read is stable across frames (the map itself is unordered).
pub(super) fn tracked_entities_from(
    entities: &HashMap<i32, Tracked>,
) -> Vec<(i32, &str, [f64; 3], Option<&str>)> {
    let mut list: Vec<_> = entities
        .iter()
        .map(|(id, t)| (*id, t.kind.as_str(), t.position, t.name.as_deref()))
        .collect();
    list.sort_unstable_by_key(|(id, _, _, _)| *id);
    list
}

/// The custom name one `SetEntityData` packet sets on the tracked entity, if
/// it carries `Entity.DATA_CUSTOM_NAME` (index 2): `Some(Some(name))` for a
/// set name (its plain text), `Some(None)` for a cleared one, and `None` when
/// the packet names no name (the entity keeps its own). Mirrors what the
/// mob-data path keeps for a drawn name, for every tracked entity.
pub(super) fn tracked_name_from(values: &[(u8, i32, Value)]) -> Option<Option<String>> {
    values
        .iter()
        .find_map(|(index, _, value)| match (index, value) {
            (2, Value::OptText(name)) => Some(
                name.as_ref()
                    .map(|tag| horizon_client::entity_nbt::name_text(tag).plain()),
            ),
            (2, Value::Text(name)) => {
                Some(Some(horizon_client::entity_nbt::name_text(name).plain()))
            }
            _ => None,
        })
}

/// The tracked entities a mod's `net::entities()` sees, as the scripting
/// socket's `status` reports them: network id, registry type, the position
/// the server last sent and the custom name it set (or `null`), in the same
/// id order.
pub(super) fn net_entities_json(
    entities: &[(i32, &str, [f64; 3], Option<&str>)],
) -> Vec<serde_json::Value> {
    entities
        .iter()
        .map(|(id, kind, position, name)| {
            serde_json::json!({
                "id": id,
                "kind": kind,
                "position": position,
                "name": name,
            })
        })
        .collect()
}

/// The links the server published (`ServerLinks`), as the scripting socket's
/// `status` reports them (`net::server_links`): the drawn label, the built-in
/// kind id or `null` for a custom label, and the URL, in the server's order.
pub(super) fn net_server_links_json(
    links: &[horizon_protocol::packets::configuration::ServerLink],
) -> Vec<serde_json::Value> {
    links
        .iter()
        .map(|link| {
            let (label, kind) = super::super::server_links::link_label_plain(link);
            serde_json::json!({
                "label": label,
                "kind": kind,
                "url": link.link,
            })
        })
        .collect()
}
