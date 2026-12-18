use mk_coffee_database::{
    auth::{AuthError, BackupFailure, BackupHistory, BackupOperation},
    backup::{BackupError, Manifest, PreparedBackup},
};
use serde::{Deserialize, Serialize};
use std::{io, sync::Mutex};
use tauri::Manager;
use tauri_plugin_dialog::{DialogExt, FilePath};
use tauri_plugin_fs::{FsExt, OpenOptions};
use uuid::Uuid;

#[derive(Default)]
pub struct Selection(Mutex<Option<SelectedBackup>>);

struct SelectedBackup {
    token: String,
    prepared: PreparedBackup,
    actor: Option<String>,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Request {
    Create,
    Inspect,
    History,
    Restore { token: String },
    Cancel,
}

#[derive(Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Response {
    Cancelled,
    Selected { token: String, manifest: Manifest },
    Created { manifest: Manifest },
    Restored,
    History { entries: Vec<BackupHistory> },
}

#[tauri::command]
pub async fn backup_action(
    app: tauri::AppHandle,
    request: Request,
) -> Result<Response, BackupFailure> {
    tauri::async_runtime::spawn_blocking(move || execute(&app, request))
        .await
        .map_err(|_| AuthError::DatabaseUnavailable)?
}

fn execute(app: &tauri::AppHandle, request: Request) -> Result<Response, BackupFailure> {
    let auth = app.state::<crate::profiles::Profiles>().documents()?;
    let selection = app.state::<Selection>();
    match request {
        Request::Create => {
            auth.check_backup(BackupOperation::Create)?;
            let Some(destination) = app
                .dialog()
                .file()
                .add_filter("MK COFFEE", &["mkb"])
                .set_file_name(format!("mkcoffee-{}.mkb", Uuid::new_v4()))
                .blocking_save_file()
            else {
                return Ok(Response::Cancelled);
            };
            let manifest =
                auth.export_backup(|contents| publish(app, contents, destination, "mkb"))?;
            Ok(Response::Created { manifest })
        }
        Request::Inspect => {
            auth.check_backup(BackupOperation::Restore)?;
            let Some(path) = app
                .dialog()
                .file()
                .add_filter("MK COFFEE", &["mkb"])
                .blocking_pick_file()
            else {
                return Ok(Response::Cancelled);
            };
            let mut file = app
                .fs()
                .open(path, OpenOptions::new().read(true).clone())
                .map_err(|_| BackupError::StorageUnavailable)?;
            let (prepared, actor) = auth.prepare_restore(&mut file)?;
            let manifest = prepared.manifest.clone();
            let token = Uuid::new_v4().to_string();
            *selection
                .0
                .lock()
                .map_err(|_| BackupError::StorageUnavailable)? = Some(SelectedBackup {
                token: token.clone(),
                prepared,
                actor,
            });
            Ok(Response::Selected { token, manifest })
        }
        Request::Restore { token } => {
            let mut state = selection
                .0
                .lock()
                .map_err(|_| BackupError::StorageUnavailable)?;
            if !state.as_ref().is_some_and(|pending| pending.token == token) {
                return Err(BackupError::InvalidContainer.into());
            }
            let pending = state.take().ok_or(BackupError::InvalidContainer)?;
            drop(state);
            auth.restore(pending.prepared, pending.actor.as_deref())?;
            Ok(Response::Restored)
        }
        Request::Cancel => {
            selection
                .0
                .lock()
                .map_err(|_| BackupError::StorageUnavailable)?
                .take();
            Ok(Response::Cancelled)
        }
        Request::History => Ok(Response::History {
            entries: auth.backup_history()?,
        }),
    }
}

pub(crate) fn publish(
    app: &tauri::AppHandle,
    source: &mut impl io::Read,
    destination: FilePath,
    extension: &str,
) -> io::Result<()> {
    match destination {
        FilePath::Path(path) => {
            if path.extension().and_then(|ext| ext.to_str()) != Some(extension) {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "Unexpected destination type",
                ));
            }
            let directory = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
            let mut staged = tempfile::NamedTempFile::new_in(directory)?;
            io::copy(source, staged.as_file_mut())?;
            staged.as_file().sync_all()?;
            staged
                .persist_noclobber(&path)
                .map_err(|error| error.error)?;
            #[cfg(unix)]
            std::fs::File::open(directory)?.sync_all()?;
        }
        FilePath::Url(uri) => {
            if uri.scheme() != "content" {
                return Err(io::ErrorKind::InvalidInput.into());
            }
            let mut file = app
                .fs()
                .open(uri, OpenOptions::new().write(true).truncate(true).clone())?;
            io::copy(source, &mut file)?;
            file.sync_all()?;
        }
    }
    Ok(())
}

impl Selection {
    pub fn clear(&self) {
        if let Ok(mut pending) = self.0.lock() {
            pending.take();
        }
    }
}
