use mk_coffee_database::{
    auth::{Auth, AuthError},
    Database,
};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
};
use tauri::Manager;

pub struct Profiles {
    production: Arc<Auth>,
    demo: Mutex<Option<Arc<Auth>>>,
}

impl Profiles {
    pub fn new(production: Arc<Auth>) -> Self {
        Self {
            production,
            demo: Mutex::new(None),
        }
    }

    pub fn current(&self) -> Result<Arc<Auth>, AuthError> {
        let profile = self
            .demo
            .lock()
            .map_err(|_| AuthError::DatabaseUnavailable)?;
        Ok(profile
            .as_ref()
            .map_or_else(|| self.production.clone(), Arc::clone))
    }

    pub fn documents(&self) -> Result<Arc<Auth>, AuthError> {
        if self.is_demo()? {
            return Err(AuthError::Forbidden);
        }
        Ok(self.production.clone())
    }

    fn is_demo(&self) -> Result<bool, AuthError> {
        Ok(self
            .demo
            .lock()
            .map_err(|_| AuthError::DatabaseUnavailable)?
            .is_some())
    }

    fn load(&self, parent: PathBuf, password: &str) -> Result<bool, AuthError> {
        let mut profile = self
            .demo
            .lock()
            .map_err(|_| AuthError::DatabaseUnavailable)?;
        if let Some(demo) = profile.as_ref() {
            demo.verify_demo_owner(password)?;
            return Ok(true);
        }
        self.production.verify_demo_owner(password)?;
        std::fs::create_dir_all(&parent).map_err(|_| AuthError::DatabaseUnavailable)?;
        let directory = tempfile::Builder::new()
            .prefix("mk-demo-")
            .tempdir_in(parent)
            .map_err(|_| AuthError::DatabaseUnavailable)?;
        let auth = Arc::new(Auth::new(Arc::new(Database::temporary(directory))));
        auth.setup("MK COFFEE Demo", "demo", password, password)?;
        mk_coffee_database::demo::seed(&auth, password)?;
        self.production.logout()?;
        *profile = Some(auth);
        Ok(true)
    }

    fn remove(&self, password: &str) -> Result<bool, AuthError> {
        let mut profile = self
            .demo
            .lock()
            .map_err(|_| AuthError::DatabaseUnavailable)?;
        let Some(demo) = profile.as_ref() else {
            return Err(AuthError::Forbidden);
        };
        demo.verify_demo_owner(password)?;
        demo.logout()?;
        drop(profile.take());
        Ok(false)
    }
}

#[tauri::command]
pub fn demo_status(profiles: tauri::State<'_, Profiles>) -> Result<bool, AuthError> {
    profiles.is_demo()
}

#[tauri::command]
pub async fn demo_action(
    app: tauri::AppHandle,
    load: bool,
    password: crate::auth::Secret,
) -> Result<bool, AuthError> {
    tauri::async_runtime::spawn_blocking(move || {
        let profiles = app.state::<Profiles>();
        let changed = if load {
            let parent = app
                .path()
                .app_local_data_dir()
                .map_err(|_| AuthError::DatabaseUnavailable)?;
            profiles.load(parent, password.expose())
        } else {
            profiles.remove(password.expose())
        }?;
        app.state::<crate::backup::Selection>().clear();
        app.state::<crate::legacy::Selection>().clear();
        Ok(changed)
    })
    .await
    .map_err(|_| AuthError::DatabaseUnavailable)?
}
