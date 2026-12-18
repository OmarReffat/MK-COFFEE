use crate::{connect, migrate, open_database, Database, DatabaseError, APPLICATION_ID, MIGRATIONS};
use rusqlite::{Connection, OpenFlags};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{self, Read, Seek, Write},
    path::Path,
};
use tempfile::NamedTempFile;

const MAGIC: &[u8; 8] = b"MKCOFFEE";
const FORMAT_VERSION: u32 = 1;
const MAX_MANIFEST: u32 = 4096;
const MAX_DATABASE: u64 = 128 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BackupError {
    StorageUnavailable,
    InvalidContainer,
    IncompatibleVersion,
    ChecksumMismatch,
    InvalidSnapshot,
    MissingOwner,
    SizeLimit,
    RecoveryRequired,
}

impl From<DatabaseError> for BackupError {
    fn from(_: DatabaseError) -> Self {
        Self::StorageUnavailable
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Manifest {
    pub format_version: u32,
    pub application_version: String,
    pub schema_version: u32,
    pub created_at: String,
    pub database_bytes: u64,
    pub sha256: String,
}

pub struct PreparedBackup {
    pub manifest: Manifest,
    snapshot: NamedTempFile,
}

type Result<T> = std::result::Result<T, BackupError>;

impl Database {
    /// The native caller must obtain explicit destination consent and authorize the session.
    pub fn write_backup(&self, destination: &mut impl Write) -> Result<Manifest> {
        let directory = self.path.parent().ok_or(BackupError::StorageUnavailable)?;
        let (snapshot, created_at) = self.with_connection(|source| {
            let temp = stage(directory).map_err(|_| DatabaseError::StorageUnavailable)?;
            let pages: u64 =
                source.pragma_query_value(None, "page_count", |row| row.get::<_, i64>(0))? as u64;
            let size: u64 =
                source.pragma_query_value(None, "page_size", |row| row.get::<_, i64>(0))? as u64;
            if pages.saturating_mul(size) > MAX_DATABASE {
                return Ok((None, String::new()));
            }
            source.backup("main", temp.path(), None::<fn(rusqlite::backup::Progress)>)?;
            let created_at =
                source.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ','now')", [], |row| {
                    row.get::<_, String>(0)
                })?;
            Ok((Some(temp), created_at))
        })?;
        let snapshot = snapshot.ok_or(BackupError::SizeLimit)?;
        validate_snapshot(snapshot.path(), MIGRATIONS.len() as u32)?;
        let mut contents = snapshot
            .reopen()
            .map_err(|_| BackupError::StorageUnavailable)?;
        let database_bytes = contents
            .metadata()
            .map_err(|_| BackupError::StorageUnavailable)?
            .len();
        let sha256 = checksum(&mut contents)?;
        contents
            .rewind()
            .map_err(|_| BackupError::StorageUnavailable)?;
        let manifest = Manifest {
            format_version: FORMAT_VERSION,
            application_version: env!("CARGO_PKG_VERSION").to_owned(),
            schema_version: MIGRATIONS.len() as u32,
            created_at,
            database_bytes,
            sha256,
        };
        let encoded = serde_json::to_vec(&manifest).map_err(|_| BackupError::InvalidContainer)?;
        destination
            .write_all(MAGIC)
            .and_then(|()| {
                destination.write_all(&(encoded.len() as u32).to_le_bytes())?;
                destination.write_all(&encoded)?;
                io::copy(&mut contents, destination)?;
                destination.flush()
            })
            .map_err(|_| BackupError::StorageUnavailable)?;
        Ok(manifest)
    }

    /// Inspect an untrusted document without replacing or modifying the active database.
    pub fn inspect_backup(&self, source: &mut impl Read) -> Result<Manifest> {
        let directory = self.path.parent().ok_or(BackupError::StorageUnavailable)?;
        inspect(source, directory).map(|(manifest, _)| manifest)
    }
    pub fn prepare_backup(&self, source: &mut impl Read) -> Result<PreparedBackup> {
        self.acquire_process_lock()?;
        let directory = self.path.parent().ok_or(BackupError::StorageUnavailable)?;
        let (manifest, snapshot) = inspect(source, directory)?;
        Ok(PreparedBackup { manifest, snapshot })
    }

    /// Use after explicit confirmation. Caller must invalidate native sessions.
    pub fn restore_prepared(&self, backup: PreparedBackup) -> Result<Manifest> {
        self.acquire_process_lock()?;
        let directory = self.path.parent().ok_or(BackupError::StorageUnavailable)?;
        let PreparedBackup { manifest, snapshot } = backup;
        {
            let mut staged = connect(snapshot.path())?;
            migrate(&mut staged, MIGRATIONS)?;
            staged
                .execute(
                    "INSERT INTO audit_events (id, action) VALUES (?1, 'backup.restored')",
                    [uuid::Uuid::new_v4().to_string()],
                )
                .map_err(|_| BackupError::InvalidSnapshot)?;
        }
        let mut connection = self
            .connection
            .lock()
            .map_err(|_| BackupError::StorageUnavailable)?;
        if connection.is_none() {
            *connection = Some(open_database(&self.path)?);
        }

        let recovery = directory.join("mkcoffee.before-restore.db");
        let copy = stage(directory)?;
        let Some(live) = connection.as_ref() else {
            return Err(BackupError::StorageUnavailable);
        };
        live.backup("main", copy.path(), None::<fn(rusqlite::backup::Progress)>)
            .map_err(|_| BackupError::StorageUnavailable)?;
        publish(copy, &recovery)?;

        if let Some(live) = connection.take() {
            if let Err((live, _)) = live.close() {
                *connection = Some(live);
                return Err(BackupError::StorageUnavailable);
            }
        }

        if publish(snapshot, &self.path).is_ok() {
            if let Ok(restored) = open_database(&self.path) {
                *connection = Some(restored);
                return Ok(manifest);
            }
        }

        let revert = || -> Result<Connection> {
            let mut previous = stage(directory)?;
            let mut preserved =
                File::open(&recovery).map_err(|_| BackupError::StorageUnavailable)?;
            io::copy(&mut preserved, previous.as_file_mut())
                .map_err(|_| BackupError::StorageUnavailable)?;
            publish(previous, &self.path)?;
            Ok(open_database(&self.path)?)
        };
        match revert() {
            Ok(previous) => {
                *connection = Some(previous);
                Err(BackupError::StorageUnavailable)
            }
            Err(_) => Err(BackupError::RecoveryRequired),
        }
    }
}

fn inspect(source: &mut impl Read, directory: &Path) -> Result<(Manifest, NamedTempFile)> {
    let mut magic = [0; MAGIC.len()];
    let mut length = [0; 4];
    source
        .read_exact(&mut magic)
        .map_err(|_| BackupError::InvalidContainer)?;
    source
        .read_exact(&mut length)
        .map_err(|_| BackupError::InvalidContainer)?;
    let length = u32::from_le_bytes(length);
    if &magic != MAGIC || !(1..=MAX_MANIFEST).contains(&length) {
        return Err(BackupError::InvalidContainer);
    }
    let mut encoded = vec![0; length as usize];
    source
        .read_exact(&mut encoded)
        .map_err(|_| BackupError::InvalidContainer)?;
    let manifest: Manifest =
        serde_json::from_slice(&encoded).map_err(|_| BackupError::InvalidContainer)?;
    if manifest.format_version != FORMAT_VERSION
        || !(5..=MIGRATIONS.len() as u32).contains(&manifest.schema_version)
    {
        return Err(BackupError::IncompatibleVersion);
    }
    if manifest.database_bytes > MAX_DATABASE {
        return Err(BackupError::SizeLimit);
    }
    if manifest.database_bytes == 0
        || manifest.application_version.is_empty()
        || !manifest.created_at.ends_with('Z')
        || manifest.sha256.len() != 64
        || !manifest.sha256.bytes().all(|byte| byte.is_ascii_hexdigit())
    {
        return Err(BackupError::InvalidContainer);
    }
    let mut snapshot = stage(directory)?;
    let copied = io::copy(
        &mut source.take(manifest.database_bytes),
        snapshot.as_file_mut(),
    )
    .map_err(|_| BackupError::StorageUnavailable)?;
    let mut trailing = [0];
    if copied != manifest.database_bytes
        || source
            .read(&mut trailing)
            .map_err(|_| BackupError::InvalidContainer)?
            != 0
    {
        return Err(BackupError::InvalidContainer);
    }
    snapshot
        .as_file_mut()
        .rewind()
        .map_err(|_| BackupError::StorageUnavailable)?;
    if checksum(snapshot.as_file_mut())? != manifest.sha256 {
        return Err(BackupError::ChecksumMismatch);
    }
    validate_snapshot(snapshot.path(), manifest.schema_version)?;
    Ok((manifest, snapshot))
}

fn validate_snapshot(path: &Path, version: u32) -> Result<()> {
    let actual = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|_| BackupError::InvalidSnapshot)?;
    let invalid = |_| BackupError::InvalidSnapshot;
    actual
        .pragma_update(None, "trusted_schema", "OFF")
        .map_err(invalid)?;
    if actual
        .pragma_query_value(None, "application_id", |row| row.get::<_, i64>(0))
        .map_err(invalid)?
        != APPLICATION_ID
        || actual
            .pragma_query_value(None, "user_version", |row| row.get::<_, u32>(0))
            .map_err(invalid)?
            != version
        || actual
            .query_row("PRAGMA integrity_check(1)", [], |row| {
                row.get::<_, String>(0)
            })
            .map_err(invalid)?
            != "ok"
        || actual
            .prepare("PRAGMA foreign_key_check")
            .map_err(invalid)?
            .exists([])
            .map_err(invalid)?
    {
        return Err(BackupError::InvalidSnapshot);
    }
    let temp = stage(path.parent().ok_or(BackupError::StorageUnavailable)?)?;
    let mut expected = connect(temp.path())?;
    migrate(&mut expected, &MIGRATIONS[..version as usize])?;
    type SchemaEntry = (String, String, String, Option<String>);
    fn schema(conn: &Connection) -> rusqlite::Result<Vec<SchemaEntry>> {
        let mut statement = conn
            .prepare("SELECT type, name, tbl_name, sql FROM sqlite_schema ORDER BY type, name")?;
        let entries = statement.query_map([], |row| {
            let definition: Option<String> = row.get(3)?;
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                definition.map(|sql| sql.replace("\r\n", "\n")),
            ))
        })?;
        entries.collect()
    }
    if schema(&actual).map_err(invalid)? != schema(&expected).map_err(invalid)? {
        return Err(BackupError::InvalidSnapshot);
    }
    let mut owners = actual.prepare(
        "SELECT users.password_hash FROM users JOIN user_roles ON user_roles.user_id = users.id
         JOIN roles ON roles.id = user_roles.role_id WHERE users.active = 1 AND roles.code = 'owner'",
    ).map_err(invalid)?;
    let hashes = owners
        .query_map([], |row| row.get::<_, String>(0))
        .map_err(invalid)?;
    for hash in hashes {
        let hash = hash.map_err(invalid)?;
        if crate::auth::valid_password_hash(&hash) {
            return Ok(());
        }
    }
    Err(BackupError::MissingOwner)
}

fn stage(directory: &Path) -> Result<NamedTempFile> {
    NamedTempFile::new_in(directory).map_err(|_| BackupError::StorageUnavailable)
}

fn publish(staged: NamedTempFile, target: &Path) -> Result<()> {
    staged
        .as_file()
        .sync_all()
        .map_err(|_| BackupError::StorageUnavailable)?;
    let file = staged
        .persist(target)
        .map_err(|_| BackupError::StorageUnavailable)?;
    drop(file);
    #[cfg(unix)]
    File::open(target.parent().ok_or(BackupError::StorageUnavailable)?)
        .and_then(|directory| directory.sync_all())
        .map_err(|_| BackupError::StorageUnavailable)?;
    Ok(())
}

fn checksum(file: &mut File) -> Result<String> {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut digest = Sha256::new();
    let mut chunk = [0; 64 * 1024];
    loop {
        let size = file
            .read(&mut chunk)
            .map_err(|_| BackupError::StorageUnavailable)?;
        if size == 0 {
            break;
        }
        digest.update(&chunk[..size]);
    }
    Ok(digest
        .finalize()
        .iter()
        .flat_map(|byte| {
            [
                char::from(HEX[usize::from(byte >> 4)]),
                char::from(HEX[usize::from(byte & 15)]),
            ]
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::Auth;
    use std::sync::Arc;

    #[test]
    fn active_database_snapshot_round_trips_and_rejects_damage() {
        let directory = tempfile::tempdir().unwrap();
        let db = Arc::new(Database::new(directory.path().to_owned()));
        db.initialize().unwrap();
        assert_eq!(
            db.write_backup(&mut Vec::new()),
            Err(BackupError::MissingOwner)
        );
        let auth = Auth::new(db.clone());
        let password = uuid::Uuid::new_v4().to_string();
        auth.setup("Synthetic owner", "owner", &password, &password)
            .unwrap();
        let mut bytes = Vec::new();
        let manifest = db.write_backup(&mut bytes).unwrap();
        assert_eq!(db.inspect_backup(&mut bytes.as_slice()), Ok(manifest));
        let last = bytes.len() - 1;
        bytes[last] ^= 1;
        assert_eq!(
            db.inspect_backup(&mut bytes.as_slice()),
            Err(BackupError::ChecksumMismatch)
        );
        bytes.push(0);
        assert_eq!(
            db.inspect_backup(&mut bytes.as_slice()),
            Err(BackupError::InvalidContainer)
        );
        assert_eq!(
            db.inspect_backup(&mut b"../outside".as_slice()),
            Err(BackupError::InvalidContainer)
        );
    }
}

#[cfg(test)]
mod restore_tests {
    use super::*;
    use crate::auth::{Auth, AuthError, Status};
    use std::sync::Arc;

    #[test]
    fn restores_accounts_and_preserves_the_previous_database() {
        let source_dir = tempfile::tempdir().unwrap();
        let source = Arc::new(Database::new(source_dir.path().to_owned()));
        let old_password = uuid::Uuid::new_v4().to_string();
        Auth::new(source.clone())
            .setup("Source owner", "source", &old_password, &old_password)
            .unwrap();
        let mut backup = Vec::new();
        source.write_backup(&mut backup).unwrap();

        let target_dir = tempfile::tempdir().unwrap();
        let target = Arc::new(Database::new(target_dir.path().to_owned()));
        let target_password = uuid::Uuid::new_v4().to_string();
        Auth::new(target.clone())
            .setup("Target owner", "target", &target_password, &target_password)
            .unwrap();
        assert_eq!(
            Database::new(target_dir.path().to_owned()).initialize(),
            Err(DatabaseError::Busy)
        );

        let mut damaged = backup.clone();
        damaged.pop();
        assert_eq!(
            target
                .prepare_backup(&mut damaged.as_slice())
                .map(|backup| backup.manifest),
            Err(BackupError::InvalidContainer)
        );
        let prior = Auth::new(target.clone());
        assert!(matches!(
            prior.login("target", &target_password),
            Ok(Status::Authenticated { .. })
        ));
        prior.logout().unwrap();
        std::fs::create_dir(target_dir.path().join("mkcoffee.before-restore.db")).unwrap();
        let preparation = target.prepare_backup(&mut backup.as_slice()).unwrap();
        assert_eq!(
            target.restore_prepared(preparation),
            Err(BackupError::StorageUnavailable)
        );
        assert!(matches!(
            prior.login("target", &target_password),
            Ok(Status::Authenticated { .. })
        ));
        prior.logout().unwrap();
        std::fs::remove_dir(target_dir.path().join("mkcoffee.before-restore.db")).unwrap();
        let preparation = target.prepare_backup(&mut backup.as_slice()).unwrap();
        target.restore_prepared(preparation).unwrap();
        let restored = Auth::new(target);
        assert_eq!(restored.status(false), Ok(Status::Locked));
        assert_eq!(
            restored.login("target", &target_password),
            Err(AuthError::InvalidCredentials)
        );
        assert!(matches!(
            restored.login("source", &old_password),
            Ok(Status::Authenticated { .. })
        ));
        let recovery =
            Connection::open(target_dir.path().join("mkcoffee.before-restore.db")).unwrap();
        assert_eq!(
            recovery
                .query_row("SELECT username FROM users", [], |row| row
                    .get::<_, String>(0))
                .unwrap(),
            "target"
        );
    }
}

#[cfg(test)]
#[test]
fn accepts_windows_line_endings_without_accepting_schema_changes() {
    use std::sync::Arc;
    let dir = tempfile::tempdir().unwrap();
    let source = Arc::new(Database::new(dir.path().to_owned()));
    {
        let mut connection = Connection::open(&source.path).unwrap();
        connection
            .pragma_update(None, "application_id", APPLICATION_ID)
            .unwrap();
        let windows_sql: Vec<_> = MIGRATIONS
            .iter()
            .map(|sql| sql.replace('\n', "\r\n"))
            .collect();
        let definitions: Vec<_> = windows_sql.iter().map(String::as_str).collect();
        migrate(&mut connection, &definitions).unwrap();
        let crlf: bool = connection.query_row(
            "SELECT instr(sql, char(13) || char(10)) > 0 FROM sqlite_schema WHERE name = 'users'",
            [],
            |row| row.get(0),
        ).unwrap();
        assert!(crlf);
    }
    let password = uuid::Uuid::new_v4().to_string();
    crate::auth::Auth::new(source.clone())
        .setup("Synthetic owner", "owner", &password, &password)
        .unwrap();
    let mut archive = Vec::new();
    source.write_backup(&mut archive).unwrap();
    let target_dir = tempfile::tempdir().unwrap();
    let target = Database::new(target_dir.path().to_owned());
    target
        .restore_prepared(target.prepare_backup(&mut archive.as_slice()).unwrap())
        .unwrap();
    source
        .transaction(|tx| {
            tx.execute_batch("CREATE TABLE unexpected (id INTEGER PRIMARY KEY)")?;
            Ok(())
        })
        .unwrap();
    assert_eq!(
        source.write_backup(&mut Vec::new()),
        Err(BackupError::InvalidSnapshot)
    );
}

#[cfg(test)]
#[test]
fn restores_previous_schema_after_validating_its_original_structure() {
    use std::sync::Arc;
    let directory = tempfile::tempdir().unwrap();
    let source = Arc::new(Database::new(directory.path().to_owned()));
    let password = uuid::Uuid::new_v4().to_string();
    crate::auth::Auth::new(source.clone())
        .setup("Synthetic owner", "owner", &password, &password)
        .unwrap();
    let hash: String = source
        .transaction(
            |tx| Ok(tx.query_row("SELECT password_hash FROM users", [], |row| row.get(0))?),
        )
        .unwrap();

    let old = stage(directory.path()).unwrap();
    let id = uuid::Uuid::new_v4().to_string();
    {
        let mut connection = connect(old.path()).unwrap();
        connection
            .pragma_update(None, "application_id", APPLICATION_ID)
            .unwrap();
        migrate(&mut connection, &MIGRATIONS[..5]).unwrap();
        connection.execute(
            "INSERT INTO users (id, username, display_name, password_hash) VALUES (?1, 'owner', 'Synthetic owner', ?2)",
            rusqlite::params![id, hash],
        ).unwrap();
        connection.execute("INSERT INTO user_roles (user_id, role_id) SELECT ?1, id FROM roles WHERE code = 'owner'", [&id]).unwrap();
        connection
            .execute(
                "INSERT INTO cafe_tables VALUES (?1, 'Earlier table')",
                [&id],
            )
            .unwrap();
    }

    let bytes = std::fs::read(old.path()).unwrap();
    let manifest = Manifest {
        format_version: FORMAT_VERSION,
        application_version: "fixture".into(),
        schema_version: 5,
        created_at: "2026-01-01T00:00:00Z".into(),
        database_bytes: bytes.len() as u64,
        sha256: checksum(&mut old.reopen().unwrap()).unwrap(),
    };
    let encoded = serde_json::to_vec(&manifest).unwrap();
    let mut archive = MAGIC.to_vec();
    archive.extend((encoded.len() as u32).to_le_bytes());
    archive.extend(encoded);
    archive.extend(bytes);

    let target_dir = tempfile::tempdir().unwrap();
    let target = Arc::new(Database::new(target_dir.path().to_owned()));
    let prepared = target.prepare_backup(&mut archive.as_slice()).unwrap();
    assert_eq!(target.restore_prepared(prepared).unwrap().schema_version, 5);
    let auth = crate::auth::Auth::new(target);
    auth.login("owner", &password).unwrap();
    let tables = auth.table_action(crate::tables::TableAction::Read).unwrap();
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0].name, "Earlier table");
}
