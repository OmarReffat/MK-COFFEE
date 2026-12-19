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
    let mut migrations = MIGRATIONS.to_vec();
    migrations.push("CREATE TABLE partial (x INTEGER); INVALID SQL;");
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
    drop(connection);
    drop(db);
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

#[test]
fn upgrades_existing_database_and_preserves_precision() {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::new(dir.path().to_owned());
    {
        let mut conn = Connection::open(&db.path).unwrap();
        conn.pragma_update(None, "application_id", APPLICATION_ID)
            .unwrap();
        migrate(&mut conn, &MIGRATIONS[..1]).unwrap();
        conn.execute(
            "UPDATE schema_migrations SET applied_at = '2000-01-01T00:00:00Z'",
            [],
        )
        .unwrap();
    }
    db.transaction(|tx| {
        assert_eq!(tx.pragma_query_value(None, "user_version", |row| row.get::<_, i64>(0))?, MIGRATIONS.len() as i64);
        assert_eq!(tx.query_row("SELECT applied_at FROM schema_migrations WHERE version = 1", [], |row| row.get::<_, String>(0))?, "2000-01-01T00:00:00Z");
        tx.execute_batch(
            "INSERT INTO invoices (id, business_date, issued_at, currency, total_minor)
             VALUES ('00000000-0000-4000-8000-000000000001', '2026-12-05', '2026-12-05T00:00:00Z', 'EGP', 2550);
             INSERT INTO invoice_items (id, invoice_id, name_snapshot, quantity_microunits, unit_price_minor, total_minor)
             VALUES ('00000000-0000-4000-8000-000000000002', '00000000-0000-4000-8000-000000000001', 'Synthetic item', 250000, 10200, 2550);",
        )?;
        assert_eq!(tx.query_row("SELECT total_minor, quantity_microunits FROM invoice_items", [], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?))
        })?, (2550, 250000));
        assert!(tx.execute("UPDATE invoices SET total_minor = 25.5", []).is_err());
        assert!(tx.execute("UPDATE invoice_items SET invoice_id = 'missing'", []).is_err());
        Ok(())
    }).unwrap();
}

#[test]
fn refuses_an_unrelated_sqlite_database_without_modifying_it() {
    let directory = tempfile::tempdir().unwrap();
    let db = Database::new(directory.path().to_owned());
    let conn = Connection::open(&db.path).unwrap();
    conn.execute_batch(
        "CREATE TABLE other_app (value TEXT); INSERT INTO other_app VALUES ('preserve')",
    )
    .unwrap();
    drop(conn);
    let original = fs::read(&db.path).unwrap();
    assert_eq!(db.initialize(), Err(DatabaseError::UnsupportedFile));
    assert_eq!(fs::read(&db.path).unwrap(), original);
}

#[test]
fn hotfix_reopens_original_phase_04_databases_and_preserves_records() {
    for version in [6, 7, 8, 11, 13, 14] {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::new(dir.path().to_owned());
        {
            let mut conn = Connection::open(&db.path).unwrap();
            conn.pragma_update(None, "application_id", APPLICATION_ID)
                .unwrap();
            migrate(&mut conn, &MIGRATIONS[..version]).unwrap();
            conn.execute_batch(
                "INSERT INTO products(id,name) VALUES ('00000000-0000-4000-8000-000000000010','Synthetic tea');
                 INSERT INTO invoices(id,business_date,issued_at,currency,total_minor)
                 VALUES ('00000000-0000-4000-8000-000000000011','2026-01-01','2026-01-01T00:00:00Z','EGP',4500);",
            ).unwrap();
        }
        db.transaction(|tx| {
            assert_eq!(tx.pragma_query_value(None,"user_version",|r| r.get::<_, i64>(0))?, MIGRATIONS.len() as i64);
            assert_eq!(tx.query_row("SELECT name FROM products WHERE id='00000000-0000-4000-8000-000000000010'",[],|r| r.get::<_,String>(0))?, "Synthetic tea");
            assert_eq!(tx.query_row("SELECT total_minor FROM invoices WHERE id='00000000-0000-4000-8000-000000000011'",[],|r| r.get::<_, i64>(0))?,4500);
            Ok(())
        }).unwrap();
    }
}

#[test]
fn rejects_divergent_candidate_without_modifying_database() {
    let dir = tempfile::tempdir().unwrap();
    let db = Database::new(dir.path().to_owned());
    {
        let mut conn = Connection::open(&db.path).unwrap();
        conn.pragma_update(None, "application_id", APPLICATION_ID)
            .unwrap();
        migrate(&mut conn, &MIGRATIONS[..6]).unwrap();
        conn.execute_batch("CREATE TABLE stock_units(id TEXT); PRAGMA user_version=8;")
            .unwrap();
    }
    let original = fs::read(&db.path).unwrap();
    assert_eq!(db.initialize(), Err(DatabaseError::IncompatibleSchema));
    assert_eq!(fs::read(&db.path).unwrap(), original);
    assert_eq!(
        crate::auth::AuthError::from(DatabaseError::IncompatibleSchema),
        crate::auth::AuthError::DatabaseIncompatible
    );
    assert_eq!(
        crate::auth::AuthError::from(DatabaseError::FutureSchema),
        crate::auth::AuthError::DatabaseNewer
    );
}
