use mk_coffee_database::auth::{Auth, AuthError, Status};
use serde::Deserialize;
use std::sync::Arc;
use zeroize::Zeroize;

#[derive(Deserialize)]
pub struct Secret(String);

impl Drop for Secret {
    fn drop(&mut self) {
        self.0.zeroize();
    }
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Request {
    Status,
    Activity,
    Lock,
    Logout,
    Setup {
        name: String,
        username: String,
        password: Secret,
        confirmation: Secret,
    },
    Login {
        username: String,
        password: Secret,
    },
    ChangePassword {
        current: Secret,
        password: Secret,
        confirmation: Secret,
    },
}

#[tauri::command]
pub async fn auth_action(
    auth: tauri::State<'_, Arc<Auth>>,
    request: Request,
) -> Result<Status, AuthError> {
    let auth = auth.inner().clone();
    tauri::async_runtime::spawn_blocking(move || match request {
        Request::Status => auth.status(false),
        Request::Activity => auth.status(true),
        Request::Lock | Request::Logout => auth.lock(),
        Request::Setup {
            name,
            username,
            password,
            confirmation,
        } => auth.setup(&name, &username, &password.0, &confirmation.0),
        Request::Login { username, password } => auth.login(&username, &password.0),
        Request::ChangePassword {
            current,
            password,
            confirmation,
        } => auth.change_password(&current.0, &password.0, &confirmation.0),
    })
    .await
    .map_err(|_| AuthError::DatabaseUnavailable)?
}
