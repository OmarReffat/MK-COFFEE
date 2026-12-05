use crate::{Database, DatabaseError};
use argon2::{
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Algorithm, Argon2, Params, Version,
};
use rusqlite::{params, OptionalExtension, Transaction};
use serde::Serialize;
use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant, SystemTime},
};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AuthError {
    DatabaseUnavailable,
    InvalidProfile,
    PasswordPolicy,
    PasswordMismatch,
    SetupClosed,
    InvalidCredentials,
    TryLater,
    Locked,
}

impl From<DatabaseError> for AuthError {
    fn from(_: DatabaseError) -> Self {
        Self::DatabaseUnavailable
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct User {
    pub id: String,
    pub username: String,
    pub display_name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Status {
    Setup,
    Locked,
    Authenticated { user: User },
}

struct Session {
    user: User,
    revision: i64,
    last_activity: SystemTime,
}

#[derive(Default)]
struct Runtime {
    session: Option<Session>,
    failures: u32,
    retry_at: Option<Instant>,
}

pub struct Auth {
    db: Arc<Database>,
    runtime: Mutex<Runtime>,
}

type Result<T> = std::result::Result<T, AuthError>;

const OWNER_ROLE: &str = "d27233ef-c7a8-463f-abb0-2ee00d9c81c7";
const MEMORY_KIB: u32 = 19_456;
const ITERATIONS: u32 = 2;
const LANES: u32 = 1;

impl Auth {
    pub fn new(db: Arc<Database>) -> Self {
        Self {
            db,
            runtime: Mutex::new(Runtime::default()),
        }
    }

    pub fn setup(
        &self,
        name: &str,
        username: &str,
        password: &str,
        confirmation: &str,
    ) -> Result<Status> {
        let mut runtime = self
            .runtime
            .lock()
            .map_err(|_| AuthError::DatabaseUnavailable)?;
        if self.has_accounts()? {
            return Err(AuthError::SetupClosed);
        }
        let name = name.trim();
        let username = normalize_username(username).ok_or(AuthError::InvalidProfile)?;
        if name.is_empty() || name.chars().count() > 120 || name.chars().any(char::is_control) {
            return Err(AuthError::InvalidProfile);
        }
        validate_new_password(password, confirmation)?;
        let hash = hash_password(password)?;
        let user = User {
            id: uuid(),
            display_name: name.to_owned(),
            username,
        };
        let created = self.db.transaction(|tx| {
            if count_users(tx)? != 0 {
                return Ok(false);
            }
            tx.execute(
                "INSERT INTO users (id, username, display_name, password_hash) VALUES (?1, ?2, ?3, ?4)",
                params![user.id, user.username, user.display_name, hash],
            )?;
            tx.execute("INSERT INTO roles (id, code) VALUES (?1, 'owner')", [OWNER_ROLE])?;
            tx.execute(
                "INSERT INTO user_roles (user_id, role_id) VALUES (?1, ?2)",
                params![user.id, OWNER_ROLE],
            )?;
            audit(tx, &user.id, "owner.created")?;
            Ok(true)
        })?;
        if !created {
            return Err(AuthError::SetupClosed);
        }
        runtime.session = Some(Session::new(user.clone(), 0));
        Ok(Status::Authenticated { user })
    }

    pub fn login(&self, username: &str, password: &str) -> Result<Status> {
        let mut runtime = self
            .runtime
            .lock()
            .map_err(|_| AuthError::DatabaseUnavailable)?;
        if runtime.retry_at.is_some_and(|retry| retry > Instant::now()) {
            return Err(AuthError::TryLater);
        }
        if runtime.session.is_some() {
            return self.active_status(&mut runtime, false);
        }
        let username = normalize_username(username).unwrap_or_default();
        let candidate = self.db.transaction(|tx| {
            Ok(tx.query_row(
                "SELECT id, display_name, password_hash, active, security_revision FROM users WHERE username = ?1",
                [&username],
                |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?, row.get::<_, String>(2)?, row.get::<_, bool>(3)?, row.get::<_, i64>(4)?)),
            ).optional()?)
        })?;
        if password.len() <= 256 {
            if let Some((id, display_name, hash, true, revision)) = candidate {
                if verify_password(password, &hash) {
                    let replacement = if needs_upgrade(&hash) {
                        Some(hash_password(password)?)
                    } else {
                        None
                    };
                    let valid = self.db.transaction(|tx| {
                        let current: bool = tx.query_row(
                            "SELECT EXISTS(SELECT 1 FROM users WHERE id = ?1 AND active = 1 AND security_revision = ?2)",
                            params![id, revision], |row| row.get(0),
                        )?;
                        if !current { return Ok(false); }
                        if let Some(replacement) = replacement.as_ref() {
                            tx.execute("UPDATE users SET password_hash = ?1 WHERE id = ?2", params![replacement, id])?;
                        }
                        audit(tx, &id, "session.login")?;
                        Ok(true)
                    })?;
                    if valid {
                        let user = User {
                            id,
                            username,
                            display_name,
                        };
                        *runtime = Runtime {
                            session: Some(Session::new(user.clone(), revision)),
                            ..Runtime::default()
                        };
                        return Ok(Status::Authenticated { user });
                    }
                }
            } else {
                // Keep missing and disabled accounts on the same work path as a normal hash.
                let _ = hash_password(password)?;
            }
        }
        runtime.failures = runtime.failures.saturating_add(1);
        if runtime.failures >= 3 {
            runtime.retry_at = Some(
                Instant::now() + Duration::from_secs((1 << (runtime.failures - 3).min(5)).min(30)),
            );
        }
        Err(AuthError::InvalidCredentials)
    }

    pub fn status(&self, activity: bool) -> Result<Status> {
        let mut runtime = self
            .runtime
            .lock()
            .map_err(|_| AuthError::DatabaseUnavailable)?;
        if runtime.session.is_none() && !self.has_accounts()? {
            return Ok(Status::Setup);
        }
        self.active_status(&mut runtime, activity)
    }

    pub fn lock(&self) -> Result<Status> {
        let mut runtime = self
            .runtime
            .lock()
            .map_err(|_| AuthError::DatabaseUnavailable)?;
        runtime.session = None;
        Ok(Status::Locked)
    }

    pub fn change_password(&self, current: &str, new: &str, confirmation: &str) -> Result<Status> {
        let mut runtime = self
            .runtime
            .lock()
            .map_err(|_| AuthError::DatabaseUnavailable)?;
        validate_new_password(new, confirmation)?;
        if current.len() > 256
            || !matches!(
                self.active_status(&mut runtime, false)?,
                Status::Authenticated { .. }
            )
        {
            return Err(AuthError::Locked);
        }
        let session = runtime.session.as_ref().ok_or(AuthError::Locked)?;
        let previous: String = self.db.transaction(|tx| {
            Ok(tx.query_row(
                "SELECT password_hash FROM users WHERE id = ?1",
                [&session.user.id],
                |row| row.get(0),
            )?)
        })?;
        if !verify_password(current, &previous) {
            return Err(AuthError::InvalidCredentials);
        }
        let replacement = hash_password(new)?;
        let changed = self.db.transaction(|tx| {
            let changed = tx.execute(
                "UPDATE users SET password_hash = ?1, security_revision = security_revision + 1
                 WHERE id = ?2 AND active = 1 AND security_revision = ?3",
                params![replacement, session.user.id, session.revision],
            )?;
            if changed == 1 {
                audit(tx, &session.user.id, "password.changed")?;
            }
            Ok(changed == 1)
        })?;
        runtime.session = None;
        if !changed {
            return Err(AuthError::Locked);
        }
        Ok(Status::Locked)
    }

    fn has_accounts(&self) -> Result<bool> {
        Ok(self.db.transaction(|tx| Ok(count_users(tx)? > 0))?)
    }

    fn active_status(&self, runtime: &mut Runtime, activity: bool) -> Result<Status> {
        let Some(session) = runtime.session.as_mut() else {
            return Ok(Status::Locked);
        };
        let (valid, timeout) = self.db.transaction(|tx| {
            let valid = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM users WHERE id = ?1 AND active = 1 AND security_revision = ?2)",
                params![session.user.id, session.revision], |row| row.get::<_, bool>(0),
            )?;
            let timeout = tx.query_row("SELECT inactivity_seconds FROM application_settings WHERE id = 1", [], |row| row.get::<_, u32>(0))?;
            Ok((valid, timeout))
        })?;
        let expired = timeout != 0
            && session.last_activity.elapsed().map_or(true, |elapsed| {
                elapsed >= Duration::from_secs(u64::from(timeout))
            });
        if !valid || expired {
            runtime.session = None;
            return Ok(Status::Locked);
        }
        if activity {
            session.last_activity = SystemTime::now();
        }
        Ok(Status::Authenticated {
            user: session.user.clone(),
        })
    }
}

impl Session {
    fn new(user: User, revision: i64) -> Self {
        Self {
            user,
            revision,
            last_activity: SystemTime::now(),
        }
    }
}

fn count_users(tx: &Transaction<'_>) -> crate::Result<i64> {
    Ok(tx.query_row("SELECT count(*) FROM users", [], |row| row.get(0))?)
}

fn audit(tx: &Transaction<'_>, actor: &str, action: &str) -> crate::Result<()> {
    tx.execute(
        "INSERT INTO audit_events (id, actor_id, action, entity_id) VALUES (?1, ?2, ?3, ?2)",
        params![uuid(), actor, action],
    )?;
    Ok(())
}

fn uuid() -> String {
    Uuid::new_v4().to_string()
}

fn normalize_username(username: &str) -> Option<String> {
    let username = username.trim();
    ((3..=64).contains(&username.len())
        && username
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-')))
    .then(|| username.to_ascii_lowercase())
}

fn validate_new_password(password: &str, confirmation: &str) -> Result<()> {
    if password.len() > 256 || password.chars().count() < 12 {
        return Err(AuthError::PasswordPolicy);
    }
    if password != confirmation {
        return Err(AuthError::PasswordMismatch);
    }
    Ok(())
}

fn hash_password(password: &str) -> Result<String> {
    let mut salt = [0; 16];
    getrandom::fill(&mut salt).map_err(|_| AuthError::DatabaseUnavailable)?;
    let salt = SaltString::encode_b64(&salt).map_err(|_| AuthError::DatabaseUnavailable)?;
    let parameters = Params::new(MEMORY_KIB, ITERATIONS, LANES, Some(32))
        .map_err(|_| AuthError::DatabaseUnavailable)?;
    Argon2::new(Algorithm::Argon2id, Version::V0x13, parameters)
        .hash_password(password.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|_| AuthError::DatabaseUnavailable)
}

fn verify_password(password: &str, hash: &str) -> bool {
    PasswordHash::new(hash).is_ok_and(|parsed| {
        let params = Params::try_from(&parsed);
        parsed.algorithm.as_str() == "argon2id"
            && parsed.version == Some(19)
            && params.is_ok_and(|params| {
                params.m_cost() <= 65_536 && params.t_cost() <= 5 && params.p_cost() <= 4
            })
            && Argon2::default()
                .verify_password(password.as_bytes(), &parsed)
                .is_ok()
    })
}

fn needs_upgrade(hash: &str) -> bool {
    PasswordHash::new(hash)
        .ok()
        .and_then(|hash| Params::try_from(&hash).ok())
        .is_some_and(|params| params.m_cost() < MEMORY_KIB || params.t_cost() < ITERATIONS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transactional_setup_login_change_and_restart() {
        let dir = tempfile::tempdir().unwrap();
        let db = Arc::new(Database::new(dir.path().to_owned()));
        let original = uuid();
        let updated = uuid();
        let auth = Auth::new(db.clone());
        assert_eq!(auth.status(false), Ok(Status::Setup));
        assert_eq!(
            auth.setup("Test Owner", "owner", &original, &updated),
            Err(AuthError::PasswordMismatch)
        );
        assert!(matches!(
            auth.setup("Test Owner", "OWNER", &original, &original),
            Ok(Status::Authenticated { .. })
        ));
        assert_eq!(
            auth.setup("Second", "other", &original, &original),
            Err(AuthError::SetupClosed)
        );
        db.transaction(|tx| {
            let stored: String =
                tx.query_row("SELECT password_hash FROM users", [], |row| row.get(0))?;
            assert!(stored.starts_with("$argon2id$v=19$m=19456,t=2,p=1$"));
            assert!(!stored.contains(&original));
            Ok(())
        })
        .unwrap();
        assert_eq!(Auth::new(db.clone()).status(false), Ok(Status::Locked));
        assert_eq!(
            auth.change_password(&original, &updated, &updated),
            Ok(Status::Locked)
        );
        assert_eq!(
            auth.login("owner", &original),
            Err(AuthError::InvalidCredentials)
        );
        assert!(matches!(
            auth.login("OWNER", &updated),
            Ok(Status::Authenticated { .. })
        ));
        assert_eq!(auth.lock(), Ok(Status::Locked));
        assert_eq!(auth.status(true), Ok(Status::Locked));
    }

    #[test]
    fn throttles_attempts_and_invalidates_expired_or_disabled_sessions() {
        let dir = tempfile::tempdir().unwrap();
        let db = Arc::new(Database::new(dir.path().to_owned()));
        let auth = Auth::new(db.clone());
        let password = uuid();
        auth.setup("Test Owner", "owner", &password, &password)
            .unwrap();
        auth.runtime
            .lock()
            .unwrap()
            .session
            .as_mut()
            .unwrap()
            .last_activity = SystemTime::now() - Duration::from_secs(301);
        assert_eq!(auth.status(true), Ok(Status::Locked));
        for _ in 0..3 {
            assert_eq!(
                auth.login("unknown", &password),
                Err(AuthError::InvalidCredentials)
            );
        }
        assert_eq!(auth.login("owner", &password), Err(AuthError::TryLater));
        let auth = Auth::new(db.clone());
        auth.login("owner", &password).unwrap();
        db.transaction(|tx| {
            tx.execute("UPDATE users SET active = 0", [])?;
            Ok(())
        })
        .unwrap();
        assert_eq!(auth.status(false), Ok(Status::Locked));
        assert_eq!(
            auth.login("owner", &password),
            Err(AuthError::InvalidCredentials)
        );
    }
}
