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
