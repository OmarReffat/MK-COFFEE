use mk_coffee_database::{
    auth::{Auth, AuthError},
    business::{BusinessAction, Reply},
};
use std::sync::Arc;

#[tauri::command]
pub async fn business_action(
    auth: tauri::State<'_, Arc<Auth>>,
    request: BusinessAction,
) -> Result<Reply, AuthError> {
    let auth = auth.inner().clone();
    tauri::async_runtime::spawn_blocking(move || auth.business_action(request))
        .await
        .map_err(|_| AuthError::DatabaseUnavailable)?
}
