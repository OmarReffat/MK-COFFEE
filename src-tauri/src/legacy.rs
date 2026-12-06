use mk_coffee_database::{
    auth::AuthError,
    legacy::{Imported, LegacyError, LegacyFailure, PreparedLegacy, Preview},
};
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use tauri::Manager;
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_fs::{FsExt, OpenOptions};
use uuid::Uuid;

#[derive(Default)]
pub struct Selection(Mutex<Option<(String, PreparedLegacy)>>);

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Request {
    Inspect,
    Import { token: String },
    Cancel,
}

#[derive(Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Response {
    Cancelled,
    Selected { token: String, preview: Preview },
    Imported { result: Imported },
}

#[tauri::command]
pub async fn legacy_action(
    app: tauri::AppHandle,
    request: Request,
) -> Result<Response, LegacyFailure> {
    tauri::async_runtime::spawn_blocking(move || execute(&app, request))
        .await
        .map_err(|_| AuthError::DatabaseUnavailable)?
}

fn execute(app: &tauri::AppHandle, request: Request) -> Result<Response, LegacyFailure> {
    let auth = app.state::<crate::profiles::Profiles>().documents()?;
    let selection = app.state::<Selection>();
    match request {
        Request::Inspect => {
            auth.check_legacy()?;
            let Some(path) = app
                .dialog()
                .file()
                .add_filter("JSON", &["json"])
                .blocking_pick_file()
            else {
                return Ok(Response::Cancelled);
            };
            let mut file = app
                .fs()
                .open(path, OpenOptions::new().read(true).clone())
                .map_err(|_| LegacyError::InvalidLegacy)?;
            let prepared = auth.prepare_legacy(&mut file)?;
            let token = Uuid::new_v4().to_string();
            let preview = prepared.preview.clone();
            *selection
                .0
                .lock()
                .map_err(|_| AuthError::DatabaseUnavailable)? = Some((token.clone(), prepared));
            Ok(Response::Selected { token, preview })
        }
        Request::Import { token } => {
            let mut state = selection
                .0
                .lock()
                .map_err(|_| AuthError::DatabaseUnavailable)?;
            if !state.as_ref().is_some_and(|(pending, _)| pending == &token) {
                return Err(LegacyError::InvalidLegacy.into());
            }
            let (_, prepared) = state.take().ok_or(LegacyError::InvalidLegacy)?;
            drop(state);
            Ok(Response::Imported {
                result: auth.import_legacy(prepared)?,
            })
        }
        Request::Cancel => {
            selection
                .0
                .lock()
                .map_err(|_| AuthError::DatabaseUnavailable)?
                .take();
            Ok(Response::Cancelled)
        }
    }
}

impl Selection {
    pub fn clear(&self) {
        if let Ok(mut pending) = self.0.lock() {
            pending.take();
        }
    }
}
