use crate::{
    auth::{Auth, AuthError},
    DatabaseError,
};
use rusqlite::{params, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};
use serde_json::Number;
use std::{
    collections::BTreeMap,
    io::{Read, Seek},
};
use uuid::Uuid;

const MAX_INPUT: u64 = 8 * 1024 * 1024;
const MAX_RECORDS: usize = 30_000;
const NAMESPACE: Uuid = Uuid::from_u128(0x391ba862_788f_414a_ac51_072b8bd81816);

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LegacyError {
    InvalidLegacy,
    LegacyPrecision,
    LegacyConflict,
    LegacyTooLarge,
    RecoveryBackupFailed,
}

#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum LegacyFailure {
    Auth(AuthError),
    Legacy(LegacyError),
}

impl From<AuthError> for LegacyFailure {
    fn from(error: AuthError) -> Self {
        Self::Auth(error)
    }
}

impl From<LegacyError> for LegacyFailure {
    fn from(error: LegacyError) -> Self {
        Self::Legacy(error)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Legacy {
    drinks: Vec<Product>,
    beans: Vec<Product>,
    invoices: Vec<Invoice>,
    expenses: Vec<Expense>,
    #[serde(deserialize_with = "unique_tables")]
    open_tables: BTreeMap<String, HeldTable>,
    export_date: Option<String>,
}

fn unique_tables<'de, D>(deserializer: D) -> Result<BTreeMap<String, HeldTable>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    struct Unique;
    impl<'de> serde::de::Visitor<'de> for Unique {
        type Value = BTreeMap<String, HeldTable>;
        fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            formatter.write_str("an object with unique table numbers")
        }
        fn visit_map<M: serde::de::MapAccess<'de>>(
            self,
            mut map: M,
        ) -> Result<Self::Value, M::Error> {
            let mut values = BTreeMap::new();
            while let Some((key, value)) = map.next_entry()? {
                if values.insert(key, value).is_some() {
                    return Err(serde::de::Error::custom("duplicate table number"));
                }
            }
            Ok(values)
        }
    }
    deserializer.deserialize_map(Unique)
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Product {
    name: String,
    price: Number,
    cost: Option<Number>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Line {
    name: String,
    price: Number,
    cost: Option<Number>,
    qty: Number,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Invoice {
    id: String,
    date: String,
    time: String,
    mode: String,
    table: Option<u32>,
    items: Vec<Line>,
    total: Number,
    cost: Option<Number>,
    note: Option<String>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Expense {
    id: u64,
    date: String,
    time: String,
    name: String,
    amount: Number,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct HeldTable {
    items: Vec<Line>,
    note: Option<String>,
}

struct Record {
    id: String,
    domain: &'static str,
    key: String,
    payload: String,
    date: Option<String>,
    amount: Option<i64>,
    cost: Option<i64>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    drinks: usize,
    beans: usize,
    invoices: usize,
    expenses: usize,
    open_tables: usize,
    duplicates: usize,
}

pub struct PreparedLegacy {
    records: Vec<Record>,
    export_date: Option<String>,
    pub preview: Preview,
    actor: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Imported {
    inserted: usize,
    duplicates: usize,
}

impl Auth {
    pub fn check_legacy(&self) -> Result<(), AuthError> {
        self.authorized(&["legacy.import"], |_, _| Ok(Ok(())))
    }

    pub fn prepare_legacy(&self, source: &mut impl Read) -> Result<PreparedLegacy, LegacyFailure> {
        self.check_legacy()?;
        let mut prepared = parse(source)?;
        let result = self.authorized(&["legacy.import"], |tx, actor| {
            prepared.actor = actor.to_owned();
            Ok(Ok(existing(tx, &prepared.records)?))
        })?;
        prepared.preview.duplicates = result.ok_or(LegacyError::LegacyConflict)?;
        Ok(prepared)
    }

    pub fn import_legacy(&self, prepared: PreparedLegacy) -> Result<Imported, LegacyFailure> {
        let mut runtime = self
            .runtime
            .lock()
            .map_err(|_| AuthError::DatabaseUnavailable)?;
        let actor = self
            .backup_actor(&mut runtime, crate::auth::BackupOperation::Create)?
            .ok_or(AuthError::Forbidden)?;
        if actor != prepared.actor {
            return Err(AuthError::Forbidden.into());
        }
        let can_import = self
            .db
            .transaction(|tx| {
                Ok(crate::auth::permissions_for(tx, &actor)?
                    .iter()
                    .any(|p| p == "legacy.import"))
            })
            .map_err(AuthError::from)?;
        if !can_import {
            return Err(AuthError::Forbidden.into());
        }

        let duplicates = self
            .db
            .transaction(|tx| existing(tx, &prepared.records))
            .map_err(AuthError::from)?
            .ok_or(LegacyError::LegacyConflict)?;
        if duplicates == prepared.records.len() {
            return Ok(Imported {
                inserted: 0,
                duplicates,
            });
        }

        let directory = self
            .db
            .path
            .parent()
            .ok_or(LegacyError::RecoveryBackupFailed)?;
        let mut recovery = tempfile::NamedTempFile::new_in(directory)
            .map_err(|_| LegacyError::RecoveryBackupFailed)?;
        self.db
            .write_backup(recovery.as_file_mut())
            .map_err(|_| LegacyError::RecoveryBackupFailed)?;
        recovery
            .as_file_mut()
            .rewind()
            .map_err(|_| LegacyError::RecoveryBackupFailed)?;
        self.db
            .inspect_backup(recovery.as_file_mut())
            .map_err(|_| LegacyError::RecoveryBackupFailed)?;
        recovery
            .as_file()
            .sync_all()
            .map_err(|_| LegacyError::RecoveryBackupFailed)?;
        recovery
            .persist(directory.join("mkcoffee.before-import.mkb"))
            .map_err(|_| LegacyError::RecoveryBackupFailed)?;
        #[cfg(unix)]
        std::fs::File::open(directory)
            .and_then(|dir| dir.sync_all())
            .map_err(|_| LegacyError::RecoveryBackupFailed)?;

        let inserted = self.db.transaction(|tx| {
            let Some(duplicates) = existing(tx, &prepared.records)? else { return Ok(None); };
            let import_id = Uuid::new_v4().to_string();
            tx.execute(
                "INSERT INTO legacy_imports (id, source_export_date, actor_id) VALUES (?1, ?2, ?3)",
                params![import_id, prepared.export_date, actor],
            )?;
            for entry in &prepared.records {
                tx.execute(
                    "INSERT INTO legacy_records (id, import_id, domain, source_key, payload, business_date, amount_minor, cost_minor)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8) ON CONFLICT(id) DO NOTHING",
                    params![entry.id, import_id, entry.domain, entry.key, entry.payload, entry.date, entry.amount, entry.cost],
                )?;
            }
            crate::auth::audit_entity(tx, &actor, "legacy.imported", &import_id)?;
            Ok(Some(Imported { inserted: prepared.records.len() - duplicates, duplicates }))
        }).map_err(AuthError::from)?;
        inserted.ok_or_else(|| LegacyError::LegacyConflict.into())
    }
}

fn existing(tx: &Transaction<'_>, records: &[Record]) -> Result<Option<usize>, DatabaseError> {
    let mut duplicates = 0;
    let mut statement = tx.prepare("SELECT payload FROM legacy_records WHERE id = ?1")?;
    for record in records {
        if let Some(previous) = statement
            .query_row([&record.id], |row| row.get::<_, String>(0))
            .optional()?
        {
            if previous != record.payload {
                return Ok(None);
            }
            duplicates += 1;
        }
    }
    Ok(Some(duplicates))
}

fn parse(source: &mut impl Read) -> Result<PreparedLegacy, LegacyError> {
    let mut bytes = Vec::new();
    source
        .take(MAX_INPUT + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| LegacyError::InvalidLegacy)?;
    if bytes.len() as u64 > MAX_INPUT {
        return Err(LegacyError::LegacyTooLarge);
    }
    let data: Legacy = serde_json::from_slice(&bytes).map_err(|_| LegacyError::InvalidLegacy)?;
    let preview = Preview {
        drinks: data.drinks.len(),
        beans: data.beans.len(),
        invoices: data.invoices.len(),
        expenses: data.expenses.len(),
        open_tables: data.open_tables.len(),
        duplicates: 0,
    };
    if preview.drinks + preview.beans + preview.invoices + preview.expenses + preview.open_tables
        > MAX_RECORDS
    {
        return Err(LegacyError::LegacyTooLarge);
    }
    if let Some(date) = data.export_date.as_deref() {
        if date.len() > 64 || !date.ends_with('Z') {
            return Err(LegacyError::InvalidLegacy);
        }
    }
    let mut records = BTreeMap::new();
    for (domain, products) in [("drink", data.drinks), ("bean", data.beans)] {
        for product in products {
            valid_text(&product.name, 250)?;
            insert(
                &mut records,
                domain,
                product.name.clone(),
                &product,
                None,
                Some(nonnegative(&product.price, 2)?),
                optional_cost(&product.cost)?,
            )?;
        }
    }
    for invoice in data.invoices {
        valid_text(&invoice.id, 100)?;
        valid_date(&invoice.date)?;
        valid_text(&invoice.time, 64)?;
        if !matches!(invoice.mode.as_str(), "takeaway" | "table" | "beans")
            || invoice.table.is_some_and(|table| table == 0)
        {
            return Err(LegacyError::InvalidLegacy);
        }
        validate_lines(&invoice.items, &invoice.note)?;
        insert(
            &mut records,
            "invoice",
            invoice.id.clone(),
            &invoice,
            Some(&invoice.date),
            Some(nonnegative(&invoice.total, 2)?),
            optional_cost(&invoice.cost)?,
        )?;
    }
    for expense in data.expenses {
        valid_text(&expense.name, 250)?;
        valid_date(&expense.date)?;
        valid_text(&expense.time, 64)?;
        insert(
            &mut records,
            "expense",
            expense.id.to_string(),
            &expense,
            Some(&expense.date),
            Some(nonnegative(&expense.amount, 2)?),
            None,
        )?;
    }
    for (number, held) in data.open_tables {
        if !number
            .parse::<u32>()
            .is_ok_and(|value| value > 0 && value.to_string() == number)
        {
            return Err(LegacyError::InvalidLegacy);
        }
        validate_lines(&held.items, &held.note)?;
        insert(&mut records, "open_table", number, &held, None, None, None)?;
    }
    Ok(PreparedLegacy {
        records: records.into_values().collect(),
        export_date: data.export_date,
        preview,
        actor: String::new(),
    })
}

fn valid_text(text: &str, max: usize) -> Result<(), LegacyError> {
    if text.trim().is_empty() || text.chars().count() > max || text.contains('\0') {
        return Err(LegacyError::InvalidLegacy);
    }
    Ok(())
}

fn valid_date(value: &str) -> Result<(), LegacyError> {
    fn parse_part(part: &str) -> Option<u32> {
        part.bytes()
            .all(|b| b.is_ascii_digit())
            .then(|| part.parse().ok())
            .flatten()
    }
    let mut parts = value.split('-');
    let date = (parts.next(), parts.next(), parts.next(), parts.next());
    let (Some(year), Some(month), Some(day), None) = date else {
        return Err(LegacyError::InvalidLegacy);
    };
    if year.len() != 4 || month.len() != 2 || day.len() != 2 {
        return Err(LegacyError::InvalidLegacy);
    }
    let (Some(year), Some(month), Some(day)) =
        (parse_part(year), parse_part(month), parse_part(day))
    else {
        return Err(LegacyError::InvalidLegacy);
    };
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        _ => 0,
    };
    if year == 0 || !(1..=days).contains(&day) {
        return Err(LegacyError::InvalidLegacy);
    }
    Ok(())
}

fn validate_lines(lines: &[Line], note: &Option<String>) -> Result<(), LegacyError> {
    if lines.is_empty()
        || lines.len() > 2000
        || note
            .as_ref()
            .is_some_and(|note| note.len() > 8192 || note.contains('\0'))
    {
        return Err(LegacyError::InvalidLegacy);
    }
    for line in lines {
        valid_text(&line.name, 250)?;
        nonnegative(&line.price, 2)?;
        optional_cost(&line.cost)?;
        if nonnegative(&line.qty, 6)? == 0 {
            return Err(LegacyError::InvalidLegacy);
        }
    }
    Ok(())
}

fn optional_cost(cost: &Option<Number>) -> Result<Option<i64>, LegacyError> {
    cost.as_ref().map(|value| nonnegative(value, 2)).transpose()
}

fn nonnegative(number: &Number, scale: usize) -> Result<i64, LegacyError> {
    let spelling = number.to_string();
    let (whole, fraction) = spelling.split_once('.').unwrap_or((&spelling, ""));
    let fraction = fraction.trim_end_matches('0');
    if fraction.len() > scale
        || whole.is_empty()
        || !whole
            .bytes()
            .chain(fraction.bytes())
            .all(|byte| byte.is_ascii_digit())
    {
        return Err(LegacyError::LegacyPrecision);
    }
    let scaled = format!("{whole}{fraction:0<width$}", width = scale);
    scaled.parse().map_err(|_| LegacyError::LegacyPrecision)
}

fn insert(
    records: &mut BTreeMap<String, Record>,
    domain: &'static str,
    key: String,
    payload: &impl Serialize,
    date: Option<&str>,
    amount: Option<i64>,
    cost: Option<i64>,
) -> Result<(), LegacyError> {
    let id = Uuid::new_v5(&NAMESPACE, format!("{domain}\0{key}").as_bytes()).to_string();
    let payload = serde_json::to_string(payload).map_err(|_| LegacyError::InvalidLegacy)?;
    if records
        .insert(
            id.clone(),
            Record {
                id,
                domain,
                key,
                payload,
                date: date.map(str::to_owned),
                amount,
                cost,
            },
        )
        .is_some()
    {
        return Err(LegacyError::LegacyConflict);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Database;
    use std::sync::Arc;

    const SAMPLE: &[u8] = br#"{
        "drinks":[{"name":"Synthetic drink","price":25.50,"cost":4.25}],
        "beans":[{"name":"Synthetic bean","price":100,"cost":null}],
        "invoices":[{"id":"INV-12345","date":"2026-12-05","time":"08:15","mode":"table","table":1,
         "items":[{"name":"Historical label","price":7.00,"qty":2,"cost":2.25}],"total":25.50,"cost":4.25,"note":"Synthetic note"}],
        "expenses":[{"id":100,"date":"2026-12-05","time":"08:15","name":"Synthetic expense","amount":0.50}],
        "openTables":{"1":{"items":[{"name":"Synthetic drink","price":25.50,"qty":1}],"note":""}},
        "exportDate":"2026-12-05T00:00:00.000Z"
    }"#;

    #[test]
    fn previews_validates_and_preserves_history_without_recalculating() {
        let dir = tempfile::tempdir().unwrap();
        let db = Arc::new(Database::new(dir.path().to_owned()));
        let auth = Auth::new(db.clone());
        assert!(matches!(
            auth.prepare_legacy(&mut &SAMPLE[..]),
            Err(LegacyFailure::Auth(AuthError::Locked))
        ));
        let password = Uuid::new_v4().to_string();
        auth.setup("Synthetic", "owner", &password, &password)
            .unwrap();
        let preview = auth.prepare_legacy(&mut &SAMPLE[..]).unwrap();
        assert_eq!(preview.preview.invoices, 1);
        assert_eq!(preview.preview.duplicates, 0);
        let result = auth.import_legacy(preview).unwrap();
        assert_eq!((result.inserted, result.duplicates), (5, 0));
        assert!(dir.path().join("mkcoffee.before-import.mkb").is_file());
        db.transaction(|tx| {
            let (amount, cost, payload): (i64, i64, String) = tx.query_row(
                "SELECT amount_minor, cost_minor, payload FROM legacy_records WHERE domain = 'invoice'", [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )?;
            assert_eq!((amount, cost), (2550, 425));
            assert!(payload.contains("Historical label"));
            assert!(payload.contains("2026-12-05"));
            assert_eq!(tx.query_row("SELECT count(*) FROM invoices", [], |row| row.get::<_, i64>(0))?, 0);
            Ok(())
        }).unwrap();
        let repeated = auth.prepare_legacy(&mut &SAMPLE[..]).unwrap();
        assert_eq!(auth.import_legacy(repeated).unwrap().inserted, 0);
        let conflict = String::from_utf8(SAMPLE.to_vec())
            .unwrap()
            .replace("\"total\":25.50", "\"total\":99.50");
        assert!(matches!(
            auth.prepare_legacy(&mut conflict.as_bytes()),
            Err(LegacyFailure::Legacy(LegacyError::LegacyConflict))
        ));
    }

    #[test]
    fn rejects_missing_fields_malformed_values_and_duplicate_records() {
        for invalid in [b"{".as_slice(), b"{}".as_slice()] {
            assert!(matches!(
                parse(&mut &invalid[..]),
                Err(LegacyError::InvalidLegacy)
            ));
        }
        let text = String::from_utf8(SAMPLE.to_vec()).unwrap();
        let bad = text.replace("\"amount\":0.50", "\"amount\":0.005");
        assert!(matches!(
            parse(&mut bad.as_bytes()),
            Err(LegacyError::LegacyPrecision)
        ));
        let duplicate = text.replace("\"name\":\"Synthetic drink\",\"price\":25.50,\"cost\":4.25}",
            "\"name\":\"Synthetic drink\",\"price\":25.50,\"cost\":4.25},{\"name\":\"Synthetic drink\",\"price\":5}");
        assert!(matches!(
            parse(&mut duplicate.as_bytes()),
            Err(LegacyError::LegacyConflict)
        ));
        assert!(matches!(
            parse(&mut text.replace("2026-12-05", "2026-02-30").as_bytes()),
            Err(LegacyError::InvalidLegacy)
        ));
    }

    #[test]
    fn rolls_back_a_partial_write_failure() {
        let dir = tempfile::tempdir().unwrap();
        let db = Arc::new(Database::new(dir.path().to_owned()));
        let auth = Auth::new(db.clone());
        let password = Uuid::new_v4().to_string();
        auth.setup("Synthetic", "owner", &password, &password)
            .unwrap();
        let preview = auth.prepare_legacy(&mut &SAMPLE[..]).unwrap();
        db.transaction(|tx| {
            tx.execute_batch(
                "CREATE TRIGGER reject_invoice BEFORE INSERT ON legacy_records
                WHEN NEW.domain = 'invoice' BEGIN SELECT RAISE(ABORT, 'synthetic'); END;",
            )?;
            Ok(())
        })
        .unwrap();
        // Test transactional writes directly because backup verification refuses modified schemas.
        let failed = db.transaction(|tx| {
            tx.execute("INSERT INTO legacy_imports (id, actor_id) SELECT '00000000-0000-4000-8000-000000000001', id FROM users", [])?;
            for record in preview.records.iter().rev() {
                tx.execute("INSERT INTO legacy_records (id, import_id, domain, source_key, payload)
                    VALUES (?1, '00000000-0000-4000-8000-000000000001', ?2, ?3, ?4)",
                    params![record.id, record.domain, record.key, record.payload])?;
            }
            Ok(())
        });
        assert!(failed.is_err());
        db.transaction(|tx| {
            assert_eq!(
                tx.query_row("SELECT count(*) FROM legacy_imports", [], |row| row
                    .get::<_, i64>(0))?,
                0
            );
            assert_eq!(
                tx.query_row("SELECT count(*) FROM legacy_records", [], |row| row
                    .get::<_, i64>(0))?,
                0
            );
            Ok(())
        })
        .unwrap();
    }
}
