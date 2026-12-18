fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("android") {
        let manifest = "gen/android/app/src/main/AndroidManifest.xml";
        let rules = "gen/android/app/src/main/res/xml/mk_data_extraction_rules.xml";
        let activity = "gen/android/app/src/main/java/com/mkcoffee/pos/MainActivity.kt";
        let receipt = "gen/android/app/src/main/java/com/mkcoffee/pos/ReceiptPlugin.kt";
        println!("cargo:rerun-if-changed={receipt}");
        println!("cargo:rerun-if-changed={activity}");
        println!("cargo:rerun-if-changed={manifest}");
        println!("cargo:rerun-if-changed={rules}");
        let configured = std::fs::read_to_string(manifest).is_ok_and(|manifest| {
            manifest.contains("android:windowSoftInputMode=\"adjustResize\"")
                && manifest.contains("android:allowBackup=\"false\"")
                && manifest.contains("android:fullBackupContent=\"false\"")
                && manifest
                    .contains("android:dataExtractionRules=\"@xml/mk_data_extraction_rules\"")
        });
        assert!(
            configured
                && std::fs::read_to_string(receipt)
                    .is_ok_and(|source| source == include_str!("android/ReceiptPlugin.kt"))
                && std::fs::read_to_string(activity)
                    .is_ok_and(|activity| activity == include_str!("android/MainActivity.kt"))
                && std::fs::read_to_string(rules)
                    .is_ok_and(|rules| rules == include_str!("android/data_extraction_rules.xml")),
            "Run node scripts/configure-android.mjs after Tauri Android initialization"
        );
    }
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&[
            "auth_action",
            "admin_action",
            "backup_action",
            "legacy_action",
            "table_action",
            "catalog_action",
            "pos_action",
            "print_receipt",
            "print_monthly_statement",
            "stock_action",
            "shop_action",
            "shop_export",
            "invoice_admin_action",
            "net_sales",
            "demo_status",
            "demo_action",
        ]),
    ))
    .expect("Failed to configure the Tauri app");
}
