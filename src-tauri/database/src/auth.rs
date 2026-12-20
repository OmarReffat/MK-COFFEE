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
    DatabaseNewer,
    DatabaseIncompatible,
    InvalidProfile,
    PasswordPolicy,
    PasswordMismatch,
    SetupClosed,
    InvalidCredentials,
    TryLater,
    Locked,
    Forbidden,
    DuplicateUsername,
    LastOwner,
    UnknownAccount,
    InvalidTableNumber,
    InvalidTableName,
    DuplicateTableNumber,
    DuplicateTableName,
    UnknownTable,
    TableHasHistory,
    InactiveTable,
    OccupiedTable,
    InvalidCatalog,
    InsufficientStock,
    InvalidStock,
    MissingCost,
    ExtraLimit,
    StockTypeLocked,
    CatalogInUse,
    InvalidImage,
    ProductUnavailable,
    OrderMissing,
    OrderClosed,
    StaleOrder,
    EmptyOrder,
    InvalidQuantity,
    InvalidDiscount,
    InvalidPayment,
    InsufficientCash,
    InvalidReason,
    InvalidFilter,
    TotalLimit,
    PrintUnavailable,
}

impl From<DatabaseError> for AuthError {
    fn from(error: DatabaseError) -> Self {
        match error {
            DatabaseError::FutureSchema => Self::DatabaseNewer,
            DatabaseError::IncompatibleSchema => Self::DatabaseIncompatible,
            _ => Self::DatabaseUnavailable,
        }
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
    ScreenLocked {
        user: User,
        roles: Vec<String>,
    },
    Authenticated {
        user: User,
        permissions: Vec<String>,
    },
}

struct Session {
    user: User,
    revision: i64,
    last_activity: SystemTime,
}

#[derive(Default)]
pub(crate) struct Runtime {
    session: Option<Session>,
    suspended_id: Option<String>,
    failures: u32,
    retry_at: Option<Instant>,
}

pub struct Auth {
    pub(crate) db: Arc<Database>,
    pub(crate) runtime: Mutex<Runtime>,
}

type Result<T> = std::result::Result<T, AuthError>;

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
            tx.execute(
                "INSERT INTO user_roles (user_id, role_id) SELECT ?1, id FROM roles WHERE code = 'owner'",
                [&user.id],
            )?;
            audit(tx, &user.id, "owner.created")?;
            Ok(true)
        })?;
        if !created {
            return Err(AuthError::SetupClosed);
        }
        runtime.session = Some(Session::new(user.clone(), 0));
        self.active_status(&mut runtime, false)
    }

    pub fn login(&self, username: &str, password: &str) -> Result<Status> {
        let mut runtime = self
            .runtime
            .lock()
            .map_err(|_| AuthError::DatabaseUnavailable)?;
        if runtime.suspended_id.is_some() {
            return Err(AuthError::Locked);
        }
        if runtime.session.is_some() {
            return self.active_status(&mut runtime, false);
        }
        let username = normalize_username(username).unwrap_or_default();
        self.authenticate(&mut runtime, &username, false, password)
    }

    pub fn unlock(&self, password: &str) -> Result<Status> {
        let mut runtime = self
            .runtime
            .lock()
            .map_err(|_| AuthError::DatabaseUnavailable)?;
        let id = runtime.suspended_id.clone().ok_or(AuthError::Locked)?;
        self.authenticate(&mut runtime, &id, true, password)
    }

    fn authenticate(
        &self,
        runtime: &mut Runtime,
        key: &str,
        unlock: bool,
        password: &str,
    ) -> Result<Status> {
        if runtime.retry_at.is_some_and(|retry| retry > Instant::now()) {
            return Err(AuthError::TryLater);
        }
        let candidate = self.db.transaction(|tx| {
            let query = if unlock {
                "SELECT id,display_name,password_hash,active,security_revision,username FROM users WHERE id=?1"
            } else {
                "SELECT id,display_name,password_hash,active,security_revision,username FROM users WHERE username=?1"
            };
            Ok(tx.query_row(query, [key], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?, row.get::<_, String>(2)?, row.get::<_, bool>(3)?, row.get::<_, i64>(4)?, row.get::<_, String>(5)?))).optional()?)
        })?;
        if password.len() <= 256 {
            if let Some((id, display_name, hash, true, revision, username)) = candidate {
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
                        audit(tx, &id, if unlock { "session.unlocked" } else { "session.login" })?;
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
                        return self.active_status(runtime, false);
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
        if let Some(session) = runtime.session.take() {
            runtime.suspended_id = Some(session.user.id);
        }
        self.locked_status(&mut runtime)
    }

    pub fn logout(&self) -> Result<Status> {
        let mut runtime = self
            .runtime
            .lock()
            .map_err(|_| AuthError::DatabaseUnavailable)?;
        runtime.session = None;
        runtime.suspended_id = None;
        Ok(Status::Locked)
    }

    fn locked_status(&self, runtime: &mut Runtime) -> Result<Status> {
        let Some(id) = runtime.suspended_id.as_deref() else {
            return Ok(Status::Locked);
        };
        let locked = self.db.transaction(|tx| {
            let user = tx.query_row(
                "SELECT id,username,display_name FROM users WHERE id=?1 AND active=1",
                [id], |r| Ok(User { id:r.get(0)?,username:r.get(1)?,display_name:r.get(2)? }),
            ).optional()?;
            let Some(user) = user else { return Ok(None); };
            let mut roles = tx.prepare("SELECT r.code FROM user_roles ur JOIN roles r ON r.id=ur.role_id WHERE ur.user_id=?1 ORDER BY r.code")?;
            let roles = roles.query_map([id], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
            Ok(Some(Status::ScreenLocked { user, roles }))
        })?;
        if let Some(locked) = locked {
            return Ok(locked);
        }
        runtime.suspended_id = None;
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
            return self.locked_status(runtime);
        };
        let permissions = self.db.transaction(|tx| {
            if session_valid(tx, session)? {
                Ok(Some(permissions_for(tx, &session.user.id)?))
            } else {
                Ok(None)
            }
        })?;
        let Some(permissions) = permissions else {
            runtime.suspended_id = runtime.session.take().map(|session| session.user.id);
            return self.locked_status(runtime);
        };
        if activity {
            session.last_activity = SystemTime::now();
        }
        Ok(Status::Authenticated {
            user: session.user.clone(),
            permissions,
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
    if password.len() > 256 || password.is_empty() {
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

fn bounded_hash(parsed: &PasswordHash<'_>) -> bool {
    parsed.algorithm.as_str() == "argon2id"
        && parsed.version == Some(19)
        && parsed.salt.is_some()
        && parsed.hash.is_some()
        && Params::try_from(parsed).is_ok_and(|params| {
            params.m_cost() <= 65_536 && params.t_cost() <= 5 && params.p_cost() <= 4
        })
}

pub(crate) fn valid_password_hash(hash: &str) -> bool {
    PasswordHash::new(hash).is_ok_and(|parsed| bounded_hash(&parsed))
}

pub(crate) fn verify_password(password: &str, hash: &str) -> bool {
    PasswordHash::new(hash).is_ok_and(|parsed| {
        bounded_hash(&parsed)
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
        let original = uuid()[..1].to_owned();
        let updated = uuid()[..6].to_owned();
        let auth = Auth::new(db.clone());
        assert_eq!(auth.status(false), Ok(Status::Setup));
        assert_eq!(
            auth.setup("Test Owner", "owner", "", ""),
            Err(AuthError::PasswordPolicy)
        );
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
            assert_ne!(stored, original);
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
        assert_eq!(auth.logout(), Ok(Status::Locked));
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
        assert!(matches!(auth.status(true), Ok(Status::ScreenLocked { .. })));
        assert!(matches!(auth.administration(), Err(AuthError::Locked)));
        assert_eq!(auth.login("owner", &password), Err(AuthError::Locked));
        assert_eq!(
            auth.unlock("wrong fixture password"),
            Err(AuthError::InvalidCredentials)
        );
        assert!(matches!(
            auth.unlock(&password),
            Ok(Status::Authenticated { .. })
        ));
        assert!(matches!(auth.lock(), Ok(Status::ScreenLocked { .. })));
        assert_eq!(auth.logout(), Ok(Status::Locked));
        assert_eq!(auth.unlock(&password), Err(AuthError::Locked));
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

fn session_valid(tx: &Transaction<'_>, session: &Session) -> crate::Result<bool> {
    let valid: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM users WHERE id = ?1 AND active = 1 AND security_revision = ?2)",
        params![session.user.id, session.revision], |row| row.get(0),
    )?;
    let timeout = tx.query_row(
        "SELECT inactivity_seconds FROM application_settings WHERE id = 1",
        [],
        |row| row.get::<_, u32>(0),
    )?;
    Ok(valid
        && (timeout == 0
            || session
                .last_activity
                .elapsed()
                .is_ok_and(|elapsed| elapsed < Duration::from_secs(u64::from(timeout)))))
}

pub(crate) fn permissions_for(tx: &Transaction<'_>, user_id: &str) -> crate::Result<Vec<String>> {
    let mut query = tx.prepare(
        "SELECT DISTINCT rp.permission FROM user_roles ur
         JOIN role_permissions rp ON rp.role_id = ur.role_id
         WHERE ur.user_id = ?1 ORDER BY rp.permission",
    )?;
    let permissions = query
        .query_map([user_id], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(permissions)
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ManagedUser {
    #[serde(flatten)]
    user: User,
    active: bool,
    roles: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Administration {
    users: Vec<ManagedUser>,
    roles: Vec<String>,
    inactivity_seconds: u32,
}

pub struct UserEdit<'a> {
    pub id: Option<&'a str>,
    pub username: &'a str,
    pub display_name: &'a str,
    pub roles: &'a [String],
    pub active: bool,
    pub password: Option<&'a str>,
}

impl Auth {
    pub fn administration(&self) -> Result<Administration> {
        self.authorized(&["users.read", "settings.manage"], |tx, _| {
            let mut query = tx.prepare(
                "SELECT id, username, display_name, active FROM users ORDER BY username",
            )?;
            let users = query.query_map([], |row| {
                Ok(ManagedUser {
                    user: User {
                        id: row.get(0)?,
                        username: row.get(1)?,
                        display_name: row.get(2)?,
                    },
                    active: row.get(3)?,
                    roles: Vec::new(),
                })
            })?;
            let mut users = users.collect::<rusqlite::Result<Vec<_>>>()?;
            let mut roles = tx.prepare(
                "SELECT roles.code FROM roles JOIN user_roles ON user_roles.role_id = roles.id
                 WHERE user_roles.user_id = ?1 ORDER BY roles.code",
            )?;
            for user in &mut users {
                user.roles = roles
                    .query_map([&user.user.id], |row| row.get(0))?
                    .collect::<rusqlite::Result<_>>()?;
            }
            let mut query = tx.prepare("SELECT code FROM roles ORDER BY code")?;
            let roles = query
                .query_map([], |row| row.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            let inactivity_seconds = tx.query_row(
                "SELECT inactivity_seconds FROM application_settings WHERE id = 1",
                [],
                |row| row.get(0),
            )?;
            Ok(Ok(Administration {
                users,
                roles,
                inactivity_seconds,
            }))
        })
    }

    pub fn save_user(&self, edit: UserEdit<'_>) -> Result<()> {
        let permission = if edit.id.is_some() {
            "users.update"
        } else {
            "users.create"
        };
        let mut required = vec![permission, "roles.manage"];
        if !edit.active {
            required.push("users.disable");
        }
        // Gate expensive hashing and return no account-specific validation to unauthorized callers.
        self.authorized(&required, |_, _| Ok(Ok(())))?;
        let username = normalize_username(edit.username).ok_or(AuthError::InvalidProfile)?;
        let name = edit.display_name.trim();
        if name.is_empty()
            || name.chars().count() > 120
            || name.chars().any(char::is_control)
            || edit.roles.is_empty()
            || edit.roles.len() > 4
        {
            return Err(AuthError::InvalidProfile);
        }
        let mut roles = edit.roles.to_vec();
        roles.sort();
        roles.dedup();
        let hash = edit
            .password
            .map(|password| {
                validate_new_password(password, password)?;
                hash_password(password)
            })
            .transpose()?;
        if edit.id.is_none() && hash.is_none() {
            return Err(AuthError::PasswordPolicy);
        }

        self.authorized(&required, |tx, actor| {
            let role_ids = roles.iter().map(|code| {
                tx.query_row("SELECT id FROM roles WHERE code = ?1", [code], |row| row.get::<_, String>(0)).optional()
            }).collect::<rusqlite::Result<Option<Vec<_>>>>()?;
            let Some(role_ids) = role_ids else { return Ok(Err(AuthError::InvalidProfile)); };
            let id = edit.id.map(str::to_owned).unwrap_or_else(uuid);
            let duplicate: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM users WHERE username = ?1 AND id <> ?2)",
                params![username, id], |row| row.get(0),
            )?;
            if duplicate { return Ok(Err(AuthError::DuplicateUsername)); }

            if edit.id.is_some() {
                let Some((active, owner)) = tx.query_row(
                    "SELECT active, EXISTS(SELECT 1 FROM user_roles JOIN roles ON roles.id = user_roles.role_id
                     WHERE user_roles.user_id = users.id AND roles.code = 'owner') FROM users WHERE id = ?1",
                    [&id], |row| Ok((row.get::<_, bool>(0)?, row.get::<_, bool>(1)?)),
                ).optional()? else { return Ok(Err(AuthError::UnknownAccount)); };
                if id == actor && hash.is_some() { return Ok(Err(AuthError::Forbidden)); }
                if active && owner && (!edit.active || !roles.iter().any(|role| role == "owner")) {
                    let others: bool = tx.query_row(
                        "SELECT EXISTS(SELECT 1 FROM users JOIN user_roles ON user_roles.user_id = users.id
                         JOIN roles ON roles.id = user_roles.role_id
                         WHERE users.active = 1 AND roles.code = 'owner' AND users.id <> ?1)",
                        [&id], |row| row.get(0),
                    )?;
                    if !others { return Ok(Err(AuthError::LastOwner)); }
                }
                tx.execute(
                    "UPDATE users SET username = ?1, display_name = ?2, active = ?3,
                     password_hash = coalesce(?4, password_hash), security_revision = security_revision + 1
                     WHERE id = ?5",
                    params![username, name, edit.active, hash, id],
                )?;
                tx.execute("DELETE FROM user_roles WHERE user_id = ?1", [&id])?;
                audit_entity(tx, actor, "user.updated", &id)?;
                audit_entity(tx, actor, "user.roles_assigned", &id)?;
                if edit.active != active {
                    audit_entity(tx, actor, if edit.active { "user.activated" } else { "user.disabled" }, &id)?;
                }
                if hash.is_some() { audit_entity(tx, actor, "password.reset", &id)?; }
            } else {
                tx.execute(
                    "INSERT INTO users (id, username, display_name, password_hash, active) VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![id, username, name, hash, edit.active],
                )?;
                audit_entity(tx, actor, "user.created", &id)?;
                audit_entity(tx, actor, "user.roles_assigned", &id)?;
            }
            for role_id in role_ids {
                tx.execute("INSERT INTO user_roles (user_id, role_id) VALUES (?1, ?2)", params![id, role_id])?;
            }
            Ok(Ok(()))
        })
    }

    pub fn configure_inactivity(&self, seconds: u32) -> Result<()> {
        self.authorized(&["settings.manage"], |tx, actor| {
            if seconds > 86_400 {
                return Ok(Err(AuthError::InvalidProfile));
            }
            tx.execute(
                "UPDATE application_settings SET inactivity_seconds = ?1 WHERE id = 1",
                [seconds],
            )?;
            audit_entity(tx, actor, "settings.inactivity_changed", "1")?;
            Ok(Ok(()))
        })
    }

    pub(crate) fn authorized<T>(
        &self,
        required: &[&str],
        operation: impl FnOnce(&Transaction<'_>, &str) -> crate::Result<Result<T>>,
    ) -> Result<T> {
        let mut runtime = self
            .runtime
            .lock()
            .map_err(|_| AuthError::DatabaseUnavailable)?;
        let session = runtime.session.as_ref().ok_or(AuthError::Locked)?;
        let result = self.db.transaction(|tx| {
            if !session_valid(tx, session)? {
                return Ok(Err(AuthError::Locked));
            }
            let grants = permissions_for(tx, &session.user.id)?;
            if required
                .iter()
                .any(|permission| !grants.iter().any(|grant| grant == permission))
            {
                return Ok(Err(AuthError::Forbidden));
            }
            operation(tx, &session.user.id)
        })?;
        if matches!(result, Err(AuthError::Locked)) {
            runtime.suspended_id = runtime.session.take().map(|session| session.user.id);
        }
        result
    }
}

pub(crate) fn audit_entity(
    tx: &Transaction<'_>,
    actor: &str,
    action: &str,
    entity: &str,
) -> crate::Result<()> {
    tx.execute(
        "INSERT INTO audit_events (id, actor_id, action, entity_id) VALUES (?1, ?2, ?3, ?4)",
        params![uuid(), actor, action, entity],
    )?;
    Ok(())
}

#[cfg(test)]
mod permissions_tests {
    use super::*;

    #[test]
    fn role_defaults_last_owner_and_revision_revocation() {
        let dir = tempfile::tempdir().unwrap();
        let db = Arc::new(Database::new(dir.path().to_owned()));
        let owner = Auth::new(db.clone());
        assert!(matches!(owner.administration(), Err(AuthError::Locked)));
        let password = uuid();
        let Status::Authenticated { user, .. } = owner
            .setup("Test Owner", "owner", &password, &password)
            .unwrap()
        else {
            panic!("expected owner");
        };
        let owner_roles = vec!["owner".to_owned()];
        assert_eq!(
            owner.save_user(UserEdit {
                id: Some(&user.id),
                username: "owner",
                display_name: "Owner",
                roles: &owner_roles,
                active: false,
                password: None,
            }),
            Err(AuthError::LastOwner)
        );

        let employee_password = uuid()[..3].to_owned();
        for (role, present, absent) in [
            ("manager", "inventory.adjust", "backup.restore"),
            ("cashier", "pos.sell", "reports.profit.read"),
            ("inventory_clerk", "purchases.manage", "pos.sell"),
        ] {
            let roles = vec![role.to_owned()];
            owner
                .save_user(UserEdit {
                    id: None,
                    username: role,
                    display_name: role,
                    roles: &roles,
                    active: true,
                    password: Some(&employee_password),
                })
                .unwrap();
            let employee = Auth::new(db.clone());
            let Status::Authenticated { user, permissions } =
                employee.login(role, &employee_password).unwrap()
            else {
                panic!("expected employee");
            };
            assert!(permissions.iter().any(|permission| permission == present));
            assert!(!permissions.iter().any(|permission| permission == absent));
            assert!(matches!(
                employee.administration(),
                Err(AuthError::Forbidden)
            ));
            assert_eq!(
                employee.save_user(UserEdit {
                    id: Some(&user.id),
                    username: role,
                    display_name: role,
                    roles: &owner_roles,
                    active: true,
                    password: None,
                }),
                Err(AuthError::Forbidden)
            );
            let reset_password = uuid()[..5].to_owned();
            owner
                .save_user(UserEdit {
                    id: Some(&user.id),
                    username: role,
                    display_name: role,
                    roles: &roles,
                    active: true,
                    password: Some(&reset_password),
                })
                .unwrap();
            assert!(matches!(
                employee.status(false),
                Ok(Status::ScreenLocked { .. })
            ));
            assert!(matches!(
                employee.unlock(&reset_password),
                Ok(Status::Authenticated { .. })
            ));
            owner
                .save_user(UserEdit {
                    id: Some(&user.id),
                    username: role,
                    display_name: role,
                    roles: &roles,
                    active: false,
                    password: None,
                })
                .unwrap();
            assert_eq!(employee.status(false), Ok(Status::Locked));
        }
        owner.configure_inactivity(0).unwrap();
        assert_eq!(owner.administration().unwrap().inactivity_seconds, 0);
    }
}

use crate::backup::{BackupError, Manifest, PreparedBackup};
use serde::Deserialize;
use std::{fs::File, io::Seek};

#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum BackupFailure {
    Auth(AuthError),
    Container(BackupError),
}

impl From<AuthError> for BackupFailure {
    fn from(error: AuthError) -> Self {
        Self::Auth(error)
    }
}

impl From<BackupError> for BackupFailure {
    fn from(error: BackupError) -> Self {
        Self::Container(error)
    }
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BackupOperation {
    Create,
    Restore,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupHistory {
    id: String,
    created_at: String,
    size_bytes: u64,
}

impl Auth {
    pub(crate) fn backup_actor(
        &self,
        runtime: &mut Runtime,
        operation: BackupOperation,
    ) -> Result<Option<String>> {
        if matches!(operation, BackupOperation::Restore) && !self.has_accounts()? {
            return Ok(None);
        }
        let Status::Authenticated { user, permissions } = self.active_status(runtime, false)?
        else {
            return Err(AuthError::Locked);
        };
        let required = match operation {
            BackupOperation::Create => "backup.create",
            BackupOperation::Restore => "backup.restore",
        };
        if !permissions.iter().any(|permission| permission == required) {
            return Err(AuthError::Forbidden);
        }
        Ok(Some(user.id))
    }

    pub fn check_backup(&self, operation: BackupOperation) -> Result<()> {
        let mut runtime = self
            .runtime
            .lock()
            .map_err(|_| AuthError::DatabaseUnavailable)?;
        self.backup_actor(&mut runtime, operation)?;
        Ok(())
    }

    pub fn export_backup(
        &self,
        publish: impl FnOnce(&mut File) -> std::io::Result<()>,
    ) -> std::result::Result<Manifest, BackupFailure> {
        let mut runtime = self
            .runtime
            .lock()
            .map_err(|_| AuthError::DatabaseUnavailable)?;
        let actor = self
            .backup_actor(&mut runtime, BackupOperation::Create)?
            .ok_or(AuthError::Forbidden)?;
        let dir = self
            .db
            .path
            .parent()
            .ok_or(BackupError::StorageUnavailable)?;
        let mut file = tempfile::tempfile_in(dir).map_err(|_| BackupError::StorageUnavailable)?;
        let manifest = self.db.write_backup(&mut file)?;
        let bytes = file
            .stream_position()
            .map_err(|_| BackupError::StorageUnavailable)?;
        file.rewind().map_err(|_| BackupError::StorageUnavailable)?;
        publish(&mut file).map_err(|_| BackupError::StorageUnavailable)?;
        self.db.transaction(|tx| {
            let id = uuid();
            tx.execute(
                "INSERT INTO backup_history (id, actor_id, created_at, schema_version, size_bytes)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![id, actor, manifest.created_at, manifest.schema_version, i64::try_from(bytes).unwrap_or(i64::MAX)],
            )?;
            audit_entity(tx, &actor, "backup.created", &id)?;
            Ok(())
        }).map_err(AuthError::from)?;
        Ok(manifest)
    }

    pub fn backup_history(&self) -> Result<Vec<BackupHistory>> {
        self.authorized(&["backup.create"], |tx, _| {
            let mut statement = tx.prepare("SELECT id, created_at, size_bytes FROM backup_history ORDER BY created_at DESC LIMIT 250")?;
            let entries = statement.query_map([], |row| Ok(BackupHistory {
                id: row.get(0)?, created_at: row.get(1)?, size_bytes: row.get::<_, i64>(2)? as u64,
            }))?;
            Ok(Ok(entries.collect::<rusqlite::Result<_>>()?))
        })
    }

    pub fn prepare_restore(
        &self,
        file: &mut File,
    ) -> std::result::Result<(PreparedBackup, Option<String>), BackupFailure> {
        let mut runtime = self
            .runtime
            .lock()
            .map_err(|_| AuthError::DatabaseUnavailable)?;
        let actor = self.backup_actor(&mut runtime, BackupOperation::Restore)?;
        Ok((self.db.prepare_backup(file)?, actor))
    }

    pub fn restore(
        &self,
        backup: PreparedBackup,
        expected_actor: Option<&str>,
    ) -> std::result::Result<Manifest, BackupFailure> {
        let mut runtime = self
            .runtime
            .lock()
            .map_err(|_| AuthError::DatabaseUnavailable)?;
        let actor = self.backup_actor(&mut runtime, BackupOperation::Restore)?;
        if actor.as_deref() != expected_actor {
            return Err(AuthError::Forbidden.into());
        }
        // The restored database may have entirely different accounts. Never carry a session across.
        *runtime = Runtime::default();
        Ok(self.db.restore_prepared(backup)?)
    }
}
