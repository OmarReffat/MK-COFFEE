use crate::profiles::Profiles;
use mk_coffee_database::{
    auth::AuthError,
    catalog::{Catalog, CatalogAction},
    pos::{PosAction, PosResponse},
};

#[tauri::command]
pub async fn catalog_action(
    auth: tauri::State<'_, Profiles>,
    request: CatalogAction,
) -> Result<Catalog, AuthError> {
    let auth = auth.current()?;
    tauri::async_runtime::spawn_blocking(move || auth.catalog_action(request))
        .await
        .map_err(|_| AuthError::DatabaseUnavailable)?
}

#[tauri::command]
pub async fn pos_action(
    auth: tauri::State<'_, Profiles>,
    request: PosAction,
) -> Result<PosResponse, AuthError> {
    let auth = auth.current()?;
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
    auth: tauri::State<'_, Profiles>,
    number: i64,
) -> Result<(), AuthError> {
    let auth = auth.current()?;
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
    auth: tauri::State<'_, Profiles>,
    request: mk_coffee_database::stock::StockAction,
) -> Result<mk_coffee_database::stock::StockResponse, AuthError> {
    let auth = auth.current()?;
    tauri::async_runtime::spawn_blocking(move || auth.stock_action(request))
        .await
        .map_err(|_| AuthError::DatabaseUnavailable)?
}

#[tauri::command]
pub async fn invoice_admin_action(
    auth: tauri::State<'_, Profiles>,
    request: mk_coffee_database::pos::InvoiceAdminAction,
    password: Option<crate::auth::Secret>,
) -> Result<mk_coffee_database::pos::InvoiceAdminResponse, AuthError> {
    let auth = auth.current()?;
    tauri::async_runtime::spawn_blocking(move || {
        auth.invoice_admin(request, password.as_ref().map(crate::auth::Secret::expose))
    })
    .await
    .map_err(|_| AuthError::DatabaseUnavailable)?
}

#[tauri::command]
pub async fn net_sales(auth: tauri::State<'_, Profiles>) -> Result<i64, AuthError> {
    let auth = auth.current()?;
    tauri::async_runtime::spawn_blocking(move || auth.net_sales())
        .await
        .map_err(|_| AuthError::DatabaseUnavailable)?
}
