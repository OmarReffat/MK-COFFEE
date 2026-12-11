use crate::profiles::Profiles;
use mk_coffee_database::{
    auth::AuthError,
    tables::{CafeTable, TableAction},
};

#[tauri::command]
pub async fn table_action(
    auth: tauri::State<'_, Profiles>,
    request: TableAction,
) -> Result<Vec<CafeTable>, AuthError> {
    let auth = auth.current()?;
    tauri::async_runtime::spawn_blocking(move || auth.table_action(request))
        .await
        .map_err(|_| AuthError::DatabaseUnavailable)?
}
