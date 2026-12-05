use mk_coffee_database::{
    auth::{Auth, AuthError},
    tables::{CafeTable, TableAction},
};
use std::sync::Arc;

#[tauri::command]
pub async fn table_action(
    auth: tauri::State<'_, Arc<Auth>>,
    request: TableAction,
) -> Result<Vec<CafeTable>, AuthError> {
    let auth = auth.inner().clone();
    tauri::async_runtime::spawn_blocking(move || auth.table_action(request))
        .await
        .map_err(|_| AuthError::DatabaseUnavailable)?
}
