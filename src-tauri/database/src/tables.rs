use crate::auth::{audit_entity, Auth, AuthError};
use rusqlite::{params, Connection, Transaction};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum TableAction {
    Read,
    Save {
        id: Option<String>,
        number: i64,
        name: String,
    },
    SetService {
        id: String,
        out_of_service: bool,
    },
    SetActive {
        id: String,
        active: bool,
    },
    Delete {
        id: String,
    },
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CafeTable {
    pub id: String,
    pub number: i64,
    pub name: String,
    pub active: bool,
    pub out_of_service: bool,
    pub created_at: String,
    pub updated_at: String,
    pub order_total_minor: Option<i64>,
    pub order_opened_at: Option<String>,
}

pub(crate) fn seed(connection: &mut Connection) -> crate::Result<()> {
    let tx = connection.transaction()?;
    for number in 1..=8 {
        insert(
            &tx,
            &Uuid::new_v4().to_string(),
            number,
            &format!("ترابيزة {number}"),
        )?;
    }
    tx.commit()?;
    Ok(())
}

fn insert(tx: &Transaction<'_>, id: &str, number: i64, name: &str) -> crate::Result<()> {
    tx.execute(
        "INSERT INTO cafe_tables (id, number, label, created_at, updated_at)
         VALUES (?1, ?2, ?3, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))",
        params![id, number, name],
    )?;
    Ok(())
}

fn read(tx: &Transaction<'_>) -> crate::Result<Vec<CafeTable>> {
    let mut query = tx.prepare(
        "SELECT id, number, label, active, out_of_service, created_at, updated_at
         FROM cafe_tables ORDER BY number",
    )?;
    let rows = query.query_map([], |row| {
        Ok(CafeTable {
            id: row.get(0)?,
            number: row.get(1)?,
            name: row.get(2)?,
            active: row.get(3)?,
            out_of_service: row.get(4)?,
            created_at: row.get(5)?,
            updated_at: row.get(6)?,
            order_total_minor: None,
            order_opened_at: None,
        })
    })?;
    let mut tables = rows.collect::<rusqlite::Result<Vec<_>>>()?;
    for table in &mut tables {
        if let Some((total, opened)) = crate::pos::table_activity(tx, &table.id)? {
            table.order_total_minor = Some(total);
            table.order_opened_at = Some(opened);
        }
    }
    Ok(tables)
}

fn mutate(
    tx: &Transaction<'_>,
    actor: &str,
    action: TableAction,
) -> crate::Result<Result<(), AuthError>> {
    let id = match &action {
        TableAction::Read => return Ok(Ok(())),
        TableAction::Save { id, .. } => id.as_deref(),
        TableAction::SetService { id, .. }
        | TableAction::SetActive { id, .. }
        | TableAction::Delete { id } => Some(id.as_str()),
    };
    if let Some(id) = id {
        if id.chars().count() != 36
            || !tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM cafe_tables WHERE id = ?1)",
                [id],
                |row| row.get::<_, bool>(0),
            )?
        {
            return Ok(Err(AuthError::UnknownTable));
        }
    }

    let blocking_id = match &action {
        TableAction::SetService {
            id,
            out_of_service: true,
        }
        | TableAction::SetActive { id, active: false }
        | TableAction::Delete { id } => Some(id),
        _ => None,
    };
    if let Some(id) = blocking_id {
        if crate::pos::table_order(tx, id)?.is_some() {
            return Ok(Err(AuthError::OccupiedTable));
        }
    }

    let (event, entity) = match action {
        TableAction::Read => return Ok(Ok(())),
        TableAction::Save { id, number, name } => {
            let name = name.trim();
            if !(1..=i64::from(i32::MAX)).contains(&number) {
                return Ok(Err(AuthError::InvalidTableNumber));
            }
            if name.is_empty() || name.chars().count() > 80 || name.chars().any(char::is_control) {
                return Ok(Err(AuthError::InvalidTableName));
            }
            let (duplicate_number, duplicate_name): (bool, bool) = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM cafe_tables WHERE number = ?1 AND id IS NOT ?3),
                        EXISTS(SELECT 1 FROM cafe_tables WHERE label = ?2 AND id IS NOT ?3)",
                params![number, name, id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )?;
            if duplicate_number {
                return Ok(Err(AuthError::DuplicateTableNumber));
            }
            if duplicate_name {
                return Ok(Err(AuthError::DuplicateTableName));
            }
            if let Some(id) = id {
                tx.execute(
                    "UPDATE cafe_tables SET number = ?1, label = ?2,
                     updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = ?3",
                    params![number, name, id],
                )?;
                ("table.updated", id)
            } else {
                let id = Uuid::new_v4().to_string();
                insert(tx, &id, number, name)?;
                ("table.created", id)
            }
        }
        TableAction::SetService { id, out_of_service } => {
            let changed = tx.execute(
                "UPDATE cafe_tables SET out_of_service = ?1,
                 updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = ?2 AND active = 1",
                params![out_of_service, id],
            )?;
            if changed == 0 {
                return Ok(Err(AuthError::InactiveTable));
            }
            (
                if out_of_service {
                    "table.out_of_service"
                } else {
                    "table.returned_to_service"
                },
                id,
            )
        }
        TableAction::SetActive { id, active } => {
            tx.execute(
                "UPDATE cafe_tables SET active = ?1,
                 updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = ?2",
                params![active, id],
            )?;
            (
                if active {
                    "table.reactivated"
                } else {
                    "table.deactivated"
                },
                id,
            )
        }
        TableAction::Delete { id } => {
            if tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM orders WHERE table_id = ?1)",
                [&id],
                |row| row.get::<_, bool>(0),
            )? {
                return Ok(Err(AuthError::TableHasHistory));
            }
            tx.execute("DELETE FROM cafe_tables WHERE id = ?1", [&id])?;
            ("table.deleted", id)
        }
    };
    audit_entity(tx, actor, event, &entity)?;
    Ok(Ok(()))
}

impl Auth {
    pub fn table_action(&self, action: TableAction) -> Result<Vec<CafeTable>, AuthError> {
        let required: &[&str] = match action {
            TableAction::Read | TableAction::SetService { .. } => &["tables.manage"],
            _ => &["tables.manage", "tables.configure"],
        };
        self.authorized(required, |tx, actor| match mutate(tx, actor, action)? {
            Ok(()) => Ok(Ok(read(tx)?)),
            Err(error) => Ok(Err(error)),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{auth::UserEdit, migrate, Database, APPLICATION_ID, MIGRATIONS};
    use std::{path::Path, sync::Arc};

    fn owner(path: &Path) -> (Arc<Database>, Auth, String) {
        let db = Arc::new(Database::new(path.to_owned()));
        let auth = Auth::new(db.clone());
        let password = Uuid::new_v4().to_string();
        auth.setup("Fixture owner", "owner", &password, &password)
            .unwrap();
        (db, auth, password)
    }

    #[test]
    fn manages_tables_and_preserves_changes_across_restart_and_backup() {
        let dir = tempfile::tempdir().unwrap();
        let (db, auth, password) = owner(dir.path());
        let tables = auth.table_action(TableAction::Read).unwrap();
        assert_eq!(tables.len(), 8);
        for (index, table) in tables.iter().enumerate() {
            assert_eq!(table.number, index as i64 + 1);
            assert_eq!(table.name, format!("ترابيزة {}", table.number));
            assert!(table.active && !table.out_of_service && table.created_at.ends_with('Z'));
        }
        let existing = tables[0].id.clone();
        let save = |id, number, name: &str| TableAction::Save {
            id,
            number,
            name: name.into(),
        };
        assert_eq!(
            auth.table_action(save(None, 1, "Duplicate")),
            Err(AuthError::DuplicateTableNumber)
        );
        assert_eq!(
            auth.table_action(save(None, 9, "ترابيزة 1")),
            Err(AuthError::DuplicateTableName)
        );
        assert_eq!(
            auth.table_action(save(None, -1, "Invalid")),
            Err(AuthError::InvalidTableNumber)
        );
        assert_eq!(
            auth.table_action(save(None, 9, "\n")),
            Err(AuthError::InvalidTableName)
        );
        let rows = auth
            .table_action(save(None, 9, "  Fixture table  "))
            .unwrap();
        let added = rows[8].id.clone();
        assert_eq!(rows[8].name, "Fixture table");
        let rows = auth
            .table_action(save(Some(added.clone()), 12, "Renamed"))
            .unwrap();
        assert_eq!(
            (rows[8].id.as_str(), rows[8].number, rows[8].name.as_str()),
            (added.as_str(), 12, "Renamed")
        );

        let rows = auth
            .table_action(TableAction::SetService {
                id: added.clone(),
                out_of_service: true,
            })
            .unwrap();
        assert!(rows[8].out_of_service);
        auth.table_action(TableAction::SetActive {
            id: added.clone(),
            active: false,
        })
        .unwrap();
        assert_eq!(
            auth.table_action(TableAction::SetService {
                id: added.clone(),
                out_of_service: false
            }),
            Err(AuthError::InactiveTable),
        );
        let rows = auth
            .table_action(TableAction::SetActive {
                id: added.clone(),
                active: true,
            })
            .unwrap();
        assert!(rows[8].active && rows[8].out_of_service);
        let rows = auth
            .table_action(TableAction::SetService {
                id: added,
                out_of_service: false,
            })
            .unwrap();
        assert!(!rows[8].out_of_service);
        db.transaction(|tx| {
            tx.execute(
                "INSERT INTO orders (id, table_id, opened_at) VALUES (?1, ?2, '2026-01-01')",
                params![Uuid::new_v4().to_string(), existing],
            )?;
            Ok(())
        })
        .unwrap();
        assert_eq!(
            auth.table_action(TableAction::Delete {
                id: existing.clone()
            }),
            Err(AuthError::TableHasHistory)
        );
        auth.table_action(TableAction::SetActive {
            id: existing,
            active: false,
        })
        .unwrap();
        let expected = auth
            .table_action(TableAction::Delete {
                id: tables[1].id.clone(),
            })
            .unwrap();
        assert_eq!(expected.len(), 8);
        assert!(!expected[0].active);
        assert!(!expected.iter().any(|table| table.number == 2));

        let mut archive = Vec::new();
        db.write_backup(&mut archive).unwrap();
        drop(auth);
        drop(db);
        let reopened = Auth::new(Arc::new(Database::new(dir.path().to_owned())));
        reopened.login("owner", &password).unwrap();
        assert_eq!(reopened.table_action(TableAction::Read).unwrap(), expected);

        let target = tempfile::tempdir().unwrap();
        let restored = Arc::new(Database::new(target.path().to_owned()));
        restored
            .restore_prepared(restored.prepare_backup(&mut archive.as_slice()).unwrap())
            .unwrap();
        let auth = Auth::new(restored);
        auth.login("owner", &password).unwrap();
        assert_eq!(auth.table_action(TableAction::Read).unwrap(), expected);
    }

    #[test]
    fn restricts_table_actions_by_role_and_session() {
        let dir = tempfile::tempdir().unwrap();
        let (db, auth, password) = owner(dir.path());
        let id = auth.table_action(TableAction::Read).unwrap()[0].id.clone();
        for role in ["manager", "cashier", "inventory_clerk"] {
            auth.save_user(UserEdit {
                id: None,
                username: role,
                display_name: role,
                roles: &[role.into()],
                active: true,
                password: Some(&password),
            })
            .unwrap();
            let member = Auth::new(db.clone());
            assert_eq!(
                member.table_action(TableAction::Read),
                Err(AuthError::Locked)
            );
            member.login(role, &password).unwrap();
            let manage = member.table_action(TableAction::SetService {
                id: id.clone(),
                out_of_service: true,
            });
            assert_eq!(manage.is_ok(), role != "inventory_clerk");
            assert_eq!(
                member.table_action(TableAction::Read).is_ok(),
                role != "inventory_clerk"
            );
            let edit = member.table_action(TableAction::Save {
                id: Some(id.clone()),
                number: 1,
                name: "Fixture table".into(),
            });
            assert_eq!(edit.is_ok(), role == "manager");
            if role == "cashier" {
                assert_eq!(
                    member.table_action(TableAction::Delete { id: id.clone() }),
                    Err(AuthError::Forbidden)
                );
                assert_eq!(
                    member.table_action(TableAction::SetActive {
                        id: id.clone(),
                        active: false
                    }),
                    Err(AuthError::Forbidden)
                );
            }
            member.logout().unwrap();
            assert_eq!(
                member.table_action(TableAction::Read),
                Err(AuthError::Locked)
            );
        }
    }

    #[test]
    fn migration_preserves_existing_configuration_and_order_ids() {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::new(dir.path().to_owned());
        let id = Uuid::new_v4().to_string();
        {
            let mut connection = Connection::open(&db.path).unwrap();
            connection
                .pragma_update(None, "application_id", APPLICATION_ID)
                .unwrap();
            migrate(&mut connection, &MIGRATIONS[..5]).unwrap();
            connection
                .execute("INSERT INTO cafe_tables VALUES (?1, 'Existing')", [&id])
                .unwrap();
            connection
                .execute(
                    "INSERT INTO orders (id, table_id, opened_at) VALUES (?1, ?2, '2026-01-01')",
                    params![Uuid::new_v4().to_string(), id],
                )
                .unwrap();
        }
        db.transaction(|tx| {
            let tables = read(tx)?;
            assert_eq!(tables.len(), 1);
            assert_eq!(
                (&tables[0].id, tables[0].number, tables[0].name.as_str()),
                (&id, 1, "Existing")
            );
            let reference: String =
                tx.query_row("SELECT table_id FROM orders", [], |row| row.get(0))?;
            assert_eq!(reference, id);
            assert!(!tx.prepare("PRAGMA foreign_key_check")?.exists([])?);
            Ok(())
        })
        .unwrap();
    }
}
