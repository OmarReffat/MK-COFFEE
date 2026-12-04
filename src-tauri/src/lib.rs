#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .run(tauri::generate_context!())
        .expect("Failed to start MK COFFEE");
}

#[cfg(test)]
mod tests {
    #[test]
    fn packaged_app_uses_local_assets_and_disallows_external_connections() {
        let config: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        assert_eq!(config["build"]["frontendDist"], "../dist");
        assert!(config["app"]["windows"][0]["url"].is_null());
        assert!(config["app"]["security"]["csp"]
            .as_str()
            .unwrap()
            .split(';')
            .any(|directive| directive.trim() == "connect-src 'none'"));
    }
}
