pub mod auth;
pub mod backup;
pub mod catalog;
pub mod demo;
pub mod legacy;
pub mod pos;
pub mod shop;
pub mod stock;
pub mod tables;

use rusqlite::{Connection, OpenFlags, Transaction, TransactionBehavior};
use std::{
    fs::{self, DirBuilder, File, OpenOptions},
    io::{ErrorKind, Read},
    path::{Path, PathBuf},
    sync::Mutex,
    time::Duration,
};

const APPLICATION_ID: i64 = 0x4d4b4346;
const SQLITE_HEADER: &[u8; 16] = b"SQLite format 3\0";
const MIGRATIONS: &[&str] = &[
    include_str!("001_initial.sql"),
    include_str!("002_domains.sql"),
    include_str!("003_sessions.sql"),
    include_str!("004_permissions.sql"),
    include_str!("005_legacy.sql"),
    include_str!("006_tables.sql"),
    include_str!("007_pos.sql"),
    include_str!("008_stock.sql"),
    include_str!("009_invoice_admin.sql"),
    include_str!("010_shop.sql"),
    include_str!("011_cash_close.sql"),
    include_str!("012_stock_links.sql"),
    include_str!("013_monthly_accounts.sql"),
    include_str!("014_invoice_extras.sql"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DatabaseError {
    StorageUnavailable,
    UnsupportedFile,
    IntegrityFailure,
    FutureSchema,
    IncompatibleSchema,
    MigrationFailed,
    Busy,
    OperationFailed,
}

impl From<rusqlite::Error> for DatabaseError {
    fn from(error: rusqlite::Error) -> Self {
        use rusqlite::ErrorCode;
        match error.sqlite_error_code() {
            Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked) => Self::Busy,
            Some(ErrorCode::CannotOpen | ErrorCode::SystemIoFailure | ErrorCode::ReadOnly) => {
                Self::StorageUnavailable
            }
            Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase) => Self::IntegrityFailure,
            _ => Self::OperationFailed,
        }
    }
}

type Result<T> = std::result::Result<T, DatabaseError>;

/// Owns the single live connection. Run operations on a blocking worker.
pub struct Database {
    path: PathBuf,
    connection: Mutex<Option<Connection>>,
    process_lock: Mutex<Option<File>>,
    _temporary: Option<tempfile::TempDir>,
}

impl Database {
    pub fn new(data_dir: PathBuf) -> Self {
        Self {
            path: data_dir.join("mkcoffee.db"),
            connection: Mutex::new(None),
            process_lock: Mutex::new(None),
            _temporary: None,
        }
    }

    pub fn temporary(directory: tempfile::TempDir) -> Self {
        let mut db = Self::new(directory.path().to_owned());
        db._temporary = Some(directory);
        db
    }

    pub fn initialize(&self) -> Result<()> {
        self.with_connection(|_| Ok(()))
    }

    pub fn sqlite_version(&self) -> Result<String> {
        self.with_connection(|connection| {
            Ok(connection.query_row("SELECT sqlite_version()", [], |row| row.get(0))?)
        })
    }

    pub fn transaction<T>(
        &self,
        operation: impl FnOnce(&Transaction<'_>) -> Result<T>,
    ) -> Result<T> {
        self.with_connection(|connection| {
            let transaction =
                connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let result = operation(&transaction)?;
            transaction.commit()?;
            Ok(result)
        })
    }

    fn with_connection<T>(
        &self,
        operation: impl FnOnce(&mut Connection) -> Result<T>,
    ) -> Result<T> {
        let mut state = self
            .connection
            .lock()
            .map_err(|_| DatabaseError::OperationFailed)?;
        if state.is_none() {
            self.acquire_process_lock()?;
            *state = Some(open_database(&self.path)?);
        }
        operation(state.as_mut().ok_or(DatabaseError::OperationFailed)?)
    }
    fn acquire_process_lock(&self) -> Result<()> {
        let mut guard = self
            .process_lock
            .lock()
            .map_err(|_| DatabaseError::OperationFailed)?;
        if guard.is_some() {
            return Ok(());
        }
        let dir = self
            .path
            .parent()
            .ok_or(DatabaseError::StorageUnavailable)?;
        create_private_directory(dir)?;
        let mut options = OpenOptions::new();
        options.read(true).write(true).create(true).truncate(false);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let lock = options
            .open(dir.join("mkcoffee.lock"))
            .map_err(|_| DatabaseError::StorageUnavailable)?;
        lock.try_lock().map_err(|_| DatabaseError::Busy)?;
        *guard = Some(lock);
        Ok(())
    }
}

fn open_database(path: &Path) -> Result<Connection> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_file() => {}
        Ok(_) => return Err(DatabaseError::UnsupportedFile),
        Err(error) if error.kind() == ErrorKind::NotFound => {
            let recovery = path.with_file_name("mkcoffee.before-restore.db");
            match fs::symlink_metadata(recovery) {
                Err(error) if error.kind() == ErrorKind::NotFound => create_database(path)?,
                _ => return Err(DatabaseError::StorageUnavailable),
            }
        }
        Err(_) => return Err(DatabaseError::StorageUnavailable),
    }
    let mut header = [0; SQLITE_HEADER.len()];
    let mut file = File::open(path).map_err(|_| DatabaseError::StorageUnavailable)?;
    file.read_exact(&mut header).map_err(|error| {
        if error.kind() == ErrorKind::UnexpectedEof {
            DatabaseError::UnsupportedFile
        } else {
            DatabaseError::StorageUnavailable
        }
    })?;
    if &header != SQLITE_HEADER {
        return Err(DatabaseError::UnsupportedFile);
    }
    drop(file);

    let identity = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    if identity.pragma_query_value(None, "application_id", |row| row.get::<_, i64>(0))?
        != APPLICATION_ID
    {
        return Err(DatabaseError::UnsupportedFile);
    }
    validate_schema_lineage(&identity, MIGRATIONS.len())?;
    drop(identity);
    let mut connection = connect(path)?;
    if connection.query_row("PRAGMA quick_check(1)", [], |row| row.get::<_, String>(0))? != "ok" {
        return Err(DatabaseError::IntegrityFailure);
    }
    migrate(&mut connection, MIGRATIONS)?;
    let journal = connection.query_row("PRAGMA journal_mode = DELETE", [], |row| {
        row.get::<_, String>(0)
    })?;
    if journal != "delete" {
        return Err(DatabaseError::OperationFailed);
    }
    Ok(connection)
}

fn connect(path: &Path) -> Result<Connection> {
    let connection = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    connection.busy_timeout(Duration::from_secs(5))?;
    connection.pragma_update(None, "foreign_keys", "ON")?;
    connection.pragma_update(None, "trusted_schema", "OFF")?;
    connection.pragma_update(None, "synchronous", "FULL")?;
    Ok(connection)
}

fn create_private_directory(parent: &Path) -> Result<()> {
    let mut directories = DirBuilder::new();
    directories.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        directories.mode(0o700);
    }
    directories
        .create(parent)
        .map_err(|_| DatabaseError::StorageUnavailable)?;
    Ok(())
}

fn create_database(path: &Path) -> Result<()> {
    let parent = path.parent().ok_or(DatabaseError::StorageUnavailable)?;
    create_private_directory(parent)?;
    let staged =
        tempfile::NamedTempFile::new_in(parent).map_err(|_| DatabaseError::StorageUnavailable)?;
    {
        let mut connection = connect(staged.path())?;
        connection.pragma_update(None, "application_id", APPLICATION_ID)?;
        migrate(&mut connection, MIGRATIONS)?;
        tables::seed(&mut connection)?;
        connection
            .close()
            .map_err(|(_, error)| DatabaseError::from(error))?;
    }
    staged
        .as_file()
        .sync_all()
        .map_err(|_| DatabaseError::StorageUnavailable)?;
    match staged.persist_noclobber(path) {
        Ok(file) => {
            drop(file);
            #[cfg(unix)]
            File::open(parent)
                .and_then(|directory| directory.sync_all())
                .map_err(|_| DatabaseError::StorageUnavailable)?;
        }
        Err(error) if error.error.kind() == ErrorKind::AlreadyExists => {
            if !fs::symlink_metadata(path).is_ok_and(|metadata| metadata.file_type().is_file()) {
                return Err(DatabaseError::UnsupportedFile);
            }
        }
        Err(_) => return Err(DatabaseError::StorageUnavailable),
    }
    Ok(())
}

// Phase 03.3 and later use product_pos_unit. The withdrawn 0.2.0 candidate
// reused schema numbers 7 and 8 for different tables. Never apply this
// migration sequence to that incompatible lineage, even with a matching app ID.
fn validate_schema_lineage(connection: &Connection, latest: usize) -> Result<()> {
    let version: u32 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if version as usize > latest {
        return Err(DatabaseError::FutureSchema);
    }
    if version >= 7 {
        let correct: bool = connection.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type='index' AND name='product_pos_unit')",
            [],
            |row| row.get(0),
        )?;
        let divergent: bool = connection.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type='table' AND name='stock_units')",
            [],
            |row| row.get(0),
        )?;
        if !correct || divergent {
            return Err(DatabaseError::IncompatibleSchema);
        }
    }
    Ok(())
}

fn migrate(connection: &mut Connection, migrations: &[&str]) -> Result<()> {
    validate_schema_lineage(connection, migrations.len())?;
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let version =
        transaction.pragma_query_value(None, "user_version", |row| row.get::<_, u32>(0))?;
    if version as usize > migrations.len() {
        return Err(DatabaseError::FutureSchema);
    }
    for (index, migration) in migrations.iter().enumerate().skip(version as usize) {
        transaction
            .execute_batch(migration)
            .map_err(|_| DatabaseError::MigrationFailed)?;
        let version = u32::try_from(index + 1).map_err(|_| DatabaseError::MigrationFailed)?;
        transaction.execute(
            "INSERT INTO schema_migrations (version) VALUES (?1)",
            [version],
        )?;
        transaction.pragma_update(None, "user_version", version)?;
    }
    transaction.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests;
