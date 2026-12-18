#[path = "../../vrc-get-gui/src/commands/shelf_native.rs"]
mod shelf_native;
pub fn local(home: &std::path::Path, q: &serde_json::Value) -> Result<serde_json::Value, String> {
    shelf_native::handle(home, q)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Неизвестная команда".to_string())
}
pub async fn network(
    home: &std::path::Path,
    q: &serde_json::Value,
) -> Result<serde_json::Value, String> {
    shelf_native::network::request(home, q)
        .await
        .map_err(|e| e.to_string())
}
