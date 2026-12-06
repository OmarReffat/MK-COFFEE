use mk_coffee_database::{
    auth::{Auth, AuthError},
    catalog::{Catalog, CatalogAction},
    pos::{PosAction, PosResponse},
};
use std::sync::Arc;

#[tauri::command]
pub async fn catalog_action(
    auth: tauri::State<'_, Arc<Auth>>,
    request: CatalogAction,
) -> Result<Catalog, AuthError> {
    let auth = auth.inner().clone();
    tauri::async_runtime::spawn_blocking(move || auth.catalog_action(request))
        .await
        .map_err(|_| AuthError::DatabaseUnavailable)?
}

#[tauri::command]
pub async fn pos_action(
    auth: tauri::State<'_, Arc<Auth>>,
    request: PosAction,
) -> Result<PosResponse, AuthError> {
    let auth = auth.inner().clone();
    tauri::async_runtime::spawn_blocking(move || auth.pos_action(request))
        .await
        .map_err(|_| AuthError::DatabaseUnavailable)?
}

#[cfg(target_os = "android")]
pub fn receipt_plugin<R: tauri::Runtime>() -> tauri::plugin::TauriPlugin<R> {
    use tauri::Manager;
    tauri::plugin::Builder::new("receipt")
        .setup(|app, api| {
            app.manage(api.register_android_plugin("com.mkcoffee.pos", "ReceiptPlugin")?);
            Ok(())
        })
        .build()
}

#[tauri::command]
pub async fn print_receipt(
    webview: tauri::Webview,
    auth: tauri::State<'_, Arc<Auth>>,
    number: i64,
) -> Result<(), AuthError> {
    let auth = auth.inner().clone();
    tauri::async_runtime::spawn_blocking(move || auth.pos_action(PosAction::Invoice { number }))
        .await
        .map_err(|_| AuthError::DatabaseUnavailable)??;
    #[cfg(target_os = "android")]
    {
        use tauri::Manager;
        let handle = webview.state::<tauri::plugin::PluginHandle<tauri::Wry>>();
        handle
            .run_mobile_plugin_async("print", ())
            .await
            .map_err(|_| AuthError::PrintUnavailable)
    }
    #[cfg(not(target_os = "android"))]
    {
        webview.print().map_err(|_| AuthError::PrintUnavailable)
    }
}

#[tauri::command]
pub async fn stock_action(
    auth: tauri::State<'_, Arc<Auth>>,
    request: mk_coffee_database::stock::StockAction,
) -> Result<mk_coffee_database::stock::StockResponse, AuthError> {
    let auth = auth.inner().clone();
    tauri::async_runtime::spawn_blocking(move || auth.stock_action(request))
        .await
        .map_err(|_| AuthError::DatabaseUnavailable)?
}
