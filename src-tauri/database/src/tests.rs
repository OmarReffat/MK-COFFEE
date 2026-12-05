use super::*;
use std::sync::Arc;

#[test]
fn commits_reopens_and_rolls_back_with_foreign_keys() {
    let dir = tempfile::tempdir().unwrap();
    {
        let db = Database::new(dir.path().to_owned());
        let version = db.sqlite_version().unwrap();
        assert!(version.starts_with("3."));
        println!("Bundled SQLite {version}");
        db.transaction(|tx| {
            tx.execute_batch(
                "CREATE TABLE parents (id INTEGER PRIMARY KEY);
                 CREATE TABLE children (id INTEGER PRIMARY KEY, parent INTEGER REFERENCES parents);
                 INSERT INTO parents VALUES (1);
                 INSERT INTO children VALUES (1, 1);",
            )?;
            Ok(())
        })
        .unwrap();
        assert!(db
            .transaction(|tx| {
                tx.execute("INSERT INTO parents VALUES (2)", [])?;
                tx.execute("INSERT INTO children VALUES (2, 99)", [])?;
                Ok(())
            })
            .is_err());
    }
    let db = Database::new(dir.path().to_owned());
    db.transaction(|tx| {
        assert_eq!(
            tx.query_row("SELECT COUNT(*) FROM parents", [], |row| row
                .get::<_, i64>(0))?,
            1
        );
        assert_eq!(
            tx.query_row("SELECT COUNT(*) FROM children", [], |row| row
                .get::<_, i64>(0))?,
            1
        );
        Ok(())
    })
    .unwrap();
}

#[test]
fn preserves_unrecognized_and_corrupted_files() {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::new(dir.path().to_owned());
    for mut bytes in [b"unrecognized data".to_vec(), SQLITE_HEADER.to_vec()] {
        bytes.resize(128, 42);
        fs::write(&db.path, &bytes).unwrap();
        assert!(db.initialize().is_err());
        assert_eq!(fs::read(&db.path).unwrap(), bytes);
    }
}

#[test]
fn refuses_an_inaccessible_location() {
    let dir = tempfile::tempdir().unwrap();
    let blocked = dir.path().join("not-a-directory");
    fs::write(&blocked, "preserve").unwrap();
    let db = Database::new(blocked.clone());
    assert_eq!(db.initialize(), Err(DatabaseError::StorageUnavailable));
    assert_eq!(fs::read_to_string(blocked).unwrap(), "preserve");
}

#[test]
fn rejects_future_version_and_migrations_are_transactional() {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::new(dir.path().to_owned());
    db.initialize().unwrap();
    let mut connection = connect(&db.path).unwrap();
    let migrations = [
        MIGRATIONS[0],
        "CREATE TABLE partial (x INTEGER); INVALID SQL;",
    ];
    assert_eq!(
        migrate(&mut connection, &migrations),
        Err(DatabaseError::MigrationFailed)
    );
    let tables: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM sqlite_schema WHERE name = 'partial'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(tables, 0);
    connection.pragma_update(None, "user_version", 99).unwrap();
    assert_eq!(
        Database::new(dir.path().to_owned()).initialize(),
        Err(DatabaseError::FutureSchema)
    );
}

#[test]
fn serializes_concurrent_writes() {
    let dir = tempfile::tempdir().unwrap();
    let db = Arc::new(Database::new(dir.path().to_owned()));
    db.transaction(|tx| {
        tx.execute_batch("CREATE TABLE events (id INTEGER PRIMARY KEY)")?;
        Ok(())
    })
    .unwrap();
    std::thread::scope(|scope| {
        for id in 0..16 {
            let db = db.clone();
            scope.spawn(move || {
                db.transaction(|tx| {
                    tx.execute("INSERT INTO events VALUES (?1)", [id])?;
                    Ok(())
                })
                .unwrap()
            });
        }
    });
    db.transaction(|tx| {
        assert_eq!(
            tx.query_row("SELECT COUNT(*) FROM events", [], |row| row
                .get::<_, i64>(0))?,
            16
        );
        Ok(())
    })
    .unwrap();
}
