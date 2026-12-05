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
        let security = &config["app"]["security"];
        let directives: std::collections::BTreeSet<_> = security["csp"]
            .as_str()
            .unwrap()
            .split(';')
            .map(str::trim)
            .collect();
        assert_eq!(
            directives,
            [
                "default-src 'self'",
                "connect-src 'none'",
                "img-src 'self' data:",
                "font-src 'self'",
                "style-src 'self'",
                "object-src 'none'",
                "base-uri 'none'",
                "form-action 'none'",
            ]
            .into_iter()
            .collect()
        );
        assert!(security["capabilities"].is_null());
        assert!(security["assetProtocol"]["enable"].is_null());
        assert!(config["plugins"].is_null());
        assert!(config["app"]["withGlobalTauri"].is_null());
        let capabilities = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("capabilities");
        assert!(
            !capabilities.exists(),
            "Review any capability additions explicitly"
        );
    }
}
