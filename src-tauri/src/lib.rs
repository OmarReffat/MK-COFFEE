mod auth;
mod backup;
mod legacy;
mod pos;
mod profiles;
mod tables;

use std::sync::Arc;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();
    #[cfg(target_os = "android")]
    let builder = builder.plugin(pos::receipt_plugin());
    builder
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(backup::Selection::default())
        .manage(legacy::Selection::default())
        .setup(|app| {
            let database = Arc::new(mk_coffee_database::Database::new(
                app.path().app_local_data_dir()?,
            ));
            app.manage(profiles::Profiles::new(Arc::new(
                mk_coffee_database::auth::Auth::new(database.clone()),
            )));
            tauri::async_runtime::spawn_blocking(move || {
                if let Err(code) = database.initialize() {
                    eprintln!("MK COFFEE database initialization: {code:?}");
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            auth::auth_action,
            auth::admin_action,
            backup::backup_action,
            legacy::legacy_action,
            tables::table_action,
            pos::catalog_action,
            pos::pos_action,
            pos::print_receipt,
            pos::print_monthly_statement,
            pos::stock_action,
            pos::shop_action,
            pos::shop_export,
            pos::invoice_admin_action,
            pos::net_sales,
            profiles::demo_status,
            profiles::demo_action
        ])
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
                "connect-src ipc: http://ipc.localhost",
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
        let capability: serde_json::Value =
            serde_json::from_str(include_str!("../capabilities/auth.json")).unwrap();
        assert_eq!(capability["windows"], serde_json::json!(["main"]));
        assert_eq!(
            capability["permissions"],
            serde_json::json!([
                "allow-auth-action",
                "allow-admin-action",
                "allow-backup-action",
                "allow-legacy-action",
                "allow-table-action",
                "allow-catalog-action",
                "allow-pos-action",
                "allow-print-receipt",
                "allow-print-monthly-statement",
                "allow-stock-action",
                "allow-shop-action",
                "allow-shop-export",
                "allow-invoice-admin-action",
                "allow-net-sales",
                "allow-demo-status",
                "allow-demo-action"
            ])
        );
        assert_eq!(capability["local"], true);
        assert!(capability["remote"].is_null());
    }
}
