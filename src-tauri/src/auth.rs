use crate::profiles::Profiles;
use mk_coffee_database::auth::{AuthError, Status};
use serde::Deserialize;
use tauri::Manager;
use zeroize::Zeroize;

#[derive(Deserialize)]
pub struct Secret(String);
impl Secret {
    pub(crate) fn expose(&self) -> &str {
        &self.0
    }
}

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
    Unlock {
        password: Secret,
    },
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
    app: tauri::AppHandle,
    auth: tauri::State<'_, Profiles>,
    request: Request,
) -> Result<Status, AuthError> {
    let auth = auth.current()?;
    let result = tauri::async_runtime::spawn_blocking(move || match request {
        Request::Status => auth.status(false),
        Request::Activity => auth.status(true),
        Request::Lock => auth.lock(),
        Request::Logout => auth.logout(),
        Request::Unlock { password } => auth.unlock(&password.0),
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
    .map_err(|_| AuthError::DatabaseUnavailable)?;
    if matches!(
        result,
        Ok(Status::Locked | Status::Setup | Status::ScreenLocked { .. })
    ) {
        app.state::<crate::backup::Selection>().clear();
        app.state::<crate::legacy::Selection>().clear();
    }
    result
}

use mk_coffee_database::auth::{Administration, UserEdit};
use serde::Serialize;

#[derive(Deserialize)]
#[serde(
    tag = "type",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum AdminRequest {
    Read,
    SaveUser {
        id: Option<String>,
        username: String,
        display_name: String,
        roles: Vec<String>,
        active: bool,
        password: Option<Secret>,
    },
    ConfigureInactivity {
        seconds: u32,
    },
}

#[derive(Serialize)]
#[serde(untagged)]
pub enum AdminResponse {
    Data(Administration),
    Saved(()),
}

#[tauri::command]
pub async fn admin_action(
    auth: tauri::State<'_, Profiles>,
    request: AdminRequest,
) -> Result<AdminResponse, AuthError> {
    let auth = auth.current()?;
    tauri::async_runtime::spawn_blocking(move || match request {
        AdminRequest::Read => auth.administration().map(AdminResponse::Data),
        AdminRequest::SaveUser {
            id,
            username,
            display_name,
            roles,
            active,
            password,
        } => auth
            .save_user(UserEdit {
                id: id.as_deref(),
                username: &username,
                display_name: &display_name,
                roles: &roles,
                active,
                password: password.as_ref().map(|secret| secret.0.as_str()),
            })
            .map(AdminResponse::Saved),
        AdminRequest::ConfigureInactivity { seconds } => {
            auth.configure_inactivity(seconds).map(AdminResponse::Saved)
        }
    })
    .await
    .map_err(|_| AuthError::DatabaseUnavailable)?
}
