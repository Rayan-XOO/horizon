/// The tracked entities a mod's `net::entities()` sees, as the scripting
/// socket's `status` reports them: network id, registry type and the position
/// the server last sent, in the same id order.
pub(super) fn net_entities_json(entities: &[(i32, &str, [f64; 3])]) -> Vec<serde_json::Value> {
    entities
        .iter()
        .map(|(id, kind, position)| {
            serde_json::json!({
                "id": id,
                "kind": kind,
                "position": position,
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
