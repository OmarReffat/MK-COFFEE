use crate::{
    auth::{audit_entity, Auth, AuthError},
    catalog::valid_text,
};
use rusqlite::{params, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub(crate) const UNIT: i64 = 1_000_000;
pub(crate) const CAP: i64 = 1_000_000_000;

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProductType {
    Regular,
    Stock,
    Weight,
}

impl ProductType {
    pub(crate) fn code(self) -> &'static str {
        match self {
            Self::Regular => "regular",
            Self::Stock => "stock",
            Self::Weight => "weight",
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StockConfig {
    pub product_type: ProductType,
    pub opening: i64,
    pub minimum: i64,
    pub measure_label: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Balance {
    pub product_id: String,
    pub item_id: String,
    pub linked: bool,
    pub name: String,
    pub product_type: String,
    pub on_hand: i64,
    pub reserved: i64,
    pub available: i64,
    pub minimum: i64,
    pub measure_label: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Movement {
    pub id: String,
    pub kind: String,
    pub quantity: i64,
    pub previous: i64,
    pub resulting: i64,
    pub actor: Option<String>,
    pub reason: String,
    pub recorded_at: String,
}

#[derive(Debug, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum StockAction {
    Read,
    Movements {
        product_id: String,
    },
    Adjust {
        product_id: String,
        operation_id: String,
        quantity: i64,
        set_balance: bool,
        reason: String,
    },
}

#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum StockResponse {
    Balances(Vec<Balance>),
    Movements(Vec<Movement>),
}

pub(crate) fn balance(tx: &Transaction<'_>, product: &str) -> crate::Result<Option<Balance>> {
    let result = tx
        .query_row(
            "SELECT p.id,p.name,p.product_type,s.on_hand,s.minimum,s.measure_label,
           COALESCE((SELECT SUM(r.quantity) FROM open_stock_requirements r WHERE r.item_id=s.id),0), s.id,p.linked_inventory_id IS NOT NULL
         FROM product_stock_links link JOIN inventory_items s ON s.id=link.item_id JOIN products p ON p.id=link.product_id WHERE p.id=?1",
            [product],
            |r| {
                let on_hand: i64 = r.get(3)?;
                let reserved: i64 = r.get(6)?;
                Ok(Balance {
                    product_id: r.get(0)?,
                    item_id: r.get(7)?,
                    linked: r.get(8)?,
                    name: r.get(1)?,
                    product_type: r.get(2)?,
                    on_hand,
                    minimum: r.get(4)?,
                    measure_label: r.get(5)?,
                    reserved,
                    available: on_hand - reserved,
                })
            },
        )
        .optional()?;
    Ok(result)
}

pub(crate) struct Change<'a> {
    pub(crate) item: &'a str,
    pub(crate) actor: &'a str,
    pub(crate) delta: i64,
    pub(crate) kind: &'a str,
    pub(crate) reason: &'a str,
    pub(crate) operation: &'a str,
    pub(crate) order: Option<&'a str>,
    pub(crate) invoice_line: Option<&'a str>,
}

pub(crate) fn record(tx: &Transaction<'_>, change: Change<'_>) -> crate::Result<()> {
    let (id, before): (String, i64) = tx.query_row(
        "SELECT id,on_hand FROM inventory_items WHERE id=?1",
        [change.item],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let after = before
        .checked_add(change.delta)
        .filter(|value| (0..=CAP).contains(value))
        .ok_or(crate::DatabaseError::OperationFailed)?;
    tx.execute(
        "UPDATE inventory_items SET on_hand=?1 WHERE id=?2",
        params![after, id],
    )?;
    tx.execute("INSERT INTO inventory_transactions(id,inventory_item_id,invoice_item_id,quantity_delta_microunits,reason,recorded_at,
                kind,previous_balance,resulting_balance,actor_id,order_id,operation_ref)
                VALUES(?1,?2,?3,?4,?5,strftime('%Y-%m-%dT%H:%M:%fZ','now'),?6,?7,?8,?9,?10,?11)",
        params![Uuid::new_v4().to_string(),id,change.invoice_line,change.delta*UNIT,change.reason,change.kind,
            before,after,change.actor,change.order,change.operation])?;
    Ok(())
}

fn item_for_product(tx: &Transaction<'_>, product: &str) -> crate::Result<String> {
    Ok(tx.query_row(
        "SELECT item_id FROM product_stock_links WHERE product_id=?1",
        [product],
        |row| row.get(0),
    )?)
}

pub(crate) fn configure(
    tx: &Transaction<'_>,
    actor: &str,
    id: &str,
    config: StockConfig,
) -> crate::Result<Result<(), AuthError>> {
    let label = config.measure_label.trim();
    if !(0..=CAP).contains(&config.opening)
        || !(0..=CAP).contains(&config.minimum)
        || !valid_text(label, 40)
    {
        return Ok(Err(AuthError::InvalidStock));
    }
    let prior: String =
        tx.query_row("SELECT product_type FROM products WHERE id=?1", [id], |r| {
            r.get(0)
        })?;
    let next = config.product_type.code();
    let explicit: Option<String> = tx.query_row(
        "SELECT linked_inventory_id FROM products WHERE id=?1",
        [id],
        |r| r.get(0),
    )?;
    if explicit.is_some() {
        return Ok(if prior == next && config.opening == 0 {
            Ok(())
        } else {
            Err(AuthError::StockTypeLocked)
        });
    }
    let previous = balance(tx, id)?;
    if prior != next {
        let linked:bool=tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM order_items i JOIN product_variants v ON v.id=i.variant_id WHERE v.product_id=?1
             UNION ALL SELECT 1 FROM invoice_items i JOIN product_variants v ON v.id=i.variant_id WHERE v.product_id=?1
             UNION ALL SELECT 1 FROM inventory_transactions m JOIN inventory_items s ON s.id=m.inventory_item_id WHERE s.product_id=?1
             UNION ALL SELECT 1 FROM product_ingredients p JOIN inventory_items s ON s.id=p.item_id WHERE s.product_id=?1
             UNION ALL SELECT 1 FROM order_ingredients p JOIN inventory_items s ON s.id=p.item_id WHERE s.product_id=?1)",
            [id],|r|r.get(0))?;
        if linked || previous.as_ref().is_some_and(|stock| stock.on_hand != 0) {
            return Ok(Err(AuthError::StockTypeLocked));
        }
        tx.execute("DELETE FROM inventory_items WHERE product_id=?1", [id])?;
    }
    if prior == next && previous.is_some() && config.opening != 0 {
        return Ok(Err(AuthError::InvalidStock));
    }
    tx.execute(
        "UPDATE products SET product_type=?1 WHERE id=?2",
        params![next, id],
    )?;
    let symbol = if next == "weight" { "g" } else { "each" };
    tx.execute(
        "UPDATE product_variants SET unit_id=(SELECT id FROM units WHERE symbol=?1) WHERE product_id=?2 AND pos_unit=1",
        params![symbol,id],
    )?;
    if next == "regular" {
        return Ok(Ok(()));
    }
    tx.execute(
        "INSERT INTO inventory_items(id,unit_id,name,product_id,minimum,measure_label)
         SELECT ?1,u.id,p.name,p.id,?2,?3 FROM products p CROSS JOIN units u WHERE p.id=?4 AND u.symbol=?5
         ON CONFLICT(product_id) WHERE product_id IS NOT NULL DO UPDATE SET minimum=excluded.minimum,measure_label=excluded.measure_label,name=excluded.name",
        params![Uuid::new_v4().to_string(),config.minimum,label,id,symbol],
    )?;
    if config.opening > 0 {
        record(
            tx,
            Change {
                item: &item_for_product(tx, id)?,
                actor,
                delta: config.opening,
                kind: "opening",
                reason: "opening",
                operation: &Uuid::new_v4().to_string(),
                order: None,
                invoice_line: None,
            },
        )?;
    }
    Ok(Ok(()))
}

fn all(tx: &Transaction<'_>) -> crate::Result<Vec<Balance>> {
    let mut query = tx.prepare("SELECT product_id FROM product_stock_links ORDER BY product_id")?;
    let mut result = Vec::new();
    for item in query.query_map([], |r| r.get::<_, String>(0))? {
        if let Some(row) = balance(tx, &item?)? {
            result.push(row);
        }
    }
    Ok(result)
}

impl Auth {
    pub fn stock_action(&self, action: StockAction) -> Result<StockResponse, AuthError> {
        let permission = if matches!(action, StockAction::Adjust { .. }) {
            "inventory.adjust"
        } else {
            "inventory.read"
        };
        self.authorized(&[permission],|tx,actor| {
            match action {
                StockAction::Read=>{},
                StockAction::Movements{product_id}=>{
                    let mut query=tx.prepare("SELECT m.id,m.kind,m.quantity_delta_microunits,m.previous_balance,m.resulting_balance,
                        u.display_name,m.reason,m.recorded_at FROM inventory_transactions m JOIN inventory_items s ON s.id=m.inventory_item_id
                        LEFT JOIN users u ON u.id=m.actor_id WHERE s.id=(SELECT item_id FROM product_stock_links WHERE product_id=?1) AND m.kind IS NOT NULL ORDER BY m.recorded_at DESC,m.rowid DESC LIMIT 200")?;
                    let rows=query.query_map([product_id],|r|Ok(Movement{id:r.get(0)?,kind:r.get(1)?,quantity:r.get::<_,i64>(2)?/UNIT,
                        previous:r.get(3)?,resulting:r.get(4)?,actor:r.get(5)?,reason:r.get(6)?,recorded_at:r.get(7)?}))?
                        .collect::<rusqlite::Result<_>>()?;
                    return Ok(Ok(StockResponse::Movements(rows)));
                }
                StockAction::Adjust{product_id,operation_id,quantity,set_balance,reason}=>{
                    let reason=reason.trim();
                    if reason.is_empty() || !valid_text(reason,300) || Uuid::parse_str(&operation_id).is_err() || !(0..=CAP).contains(&quantity) {
                        return Ok(Err(AuthError::InvalidStock));
                    }
                    let prior:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM inventory_transactions WHERE operation_ref=?1)",
                        [&operation_id],|r|r.get(0))?;
                    if !prior {
                        let Some(stock)=balance(tx,&product_id)? else{return Ok(Err(AuthError::InvalidStock));};
                        let desired=if set_balance {quantity}else{stock.on_hand+quantity};
                        if desired<stock.reserved || desired>CAP || desired==stock.on_hand { return Ok(Err(AuthError::InvalidStock)); }
                        let kind=if set_balance {"adjustment"}else{"addition"};
                        record(tx,Change{item:&item_for_product(tx,&product_id)?,actor,delta:desired-stock.on_hand,kind,reason,operation:&operation_id,
                            order:None,invoice_line:None})?;
                        audit_entity(tx,actor,"inventory.adjusted",&product_id)?;
                    }
                }
            }
            Ok(Ok(StockResponse::Balances(all(tx)?)))
        })
    }
}

pub(crate) struct Returnable {
    pub id: String,
    pub item: String,
    pub quantity: i64,
    pub name: String,
    pub direct: bool,
}

pub(crate) fn returnable(tx: &Transaction<'_>, invoice_id: &str) -> crate::Result<Vec<Returnable>> {
    let mut query = tx.prepare(
        "SELECT m.id,s.id,-m.quantity_delta_microunits/1000000,s.name,m.direct_sale
        FROM inventory_transactions m JOIN invoice_items l ON l.id=m.invoice_item_id
        JOIN inventory_items s ON s.id=m.inventory_item_id
        WHERE l.invoice_id=?1 AND m.kind='sale' AND m.quantity_delta_microunits<0 AND NOT EXISTS(
          SELECT 1 FROM inventory_transactions r WHERE r.operation_ref='return:'||m.id)
        ORDER BY m.rowid",
    )?;
    let rows = query.query_map([invoice_id], |r| {
        Ok(Returnable {
            id: r.get(0)?,
            item: r.get(1)?,
            quantity: r.get(2)?,
            name: r.get(3)?,
            direct: r.get(4)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub(crate) fn return_invoice(
    tx: &Transaction<'_>,
    invoice_id: &str,
    actor: &str,
    kind: &str,
    reason: &str,
    direct_only: bool,
) -> crate::Result<bool> {
    let rows = returnable(tx, invoice_id)?;
    let mut restored = false;
    for entry in rows
        .into_iter()
        .filter(|entry| !direct_only || entry.direct)
    {
        let (invoice_line, order, original_cost): (String, Option<String>, Option<i64>) = tx.query_row(
            "SELECT invoice_item_id,order_id,cost_per_unit_micro FROM inventory_transactions WHERE id=?1",
            [&entry.id],
            |r| Ok((r.get(0)?, r.get(1)?,r.get(2)?)),
        )?;
        let (physical, current_cost): (i64, Option<i64>) = tx.query_row(
            "SELECT on_hand,average_cost_micro FROM inventory_items WHERE id=?1",
            [&entry.item],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        record(
            tx,
            Change {
                item: &entry.item,
                actor,
                delta: entry.quantity,
                kind,
                reason,
                operation: &format!("return:{}", entry.id),
                order: order.as_deref(),
                invoice_line: Some(&invoice_line),
            },
        )?;
        let average = original_cost.and_then(|prior| {
            if physical == 0 {
                return Some(prior);
            }
            let total = i128::from(physical + entry.quantity);
            let combined = i128::from(physical) * i128::from(current_cost?)
                + i128::from(entry.quantity) * i128::from(prior);
            i64::try_from((combined + total / 2) / total).ok()
        });
        tx.execute(
            "UPDATE inventory_items SET average_cost_micro=?2 WHERE id=?1",
            params![entry.item, average],
        )?;
        restored = true;
    }
    Ok(restored)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        catalog::{CatalogAction, ImageEdit},
        pos::{Method, PosAction, PosResponse},
        tables::TableAction,
        Database,
    };
    use std::sync::Arc;
    fn quantities(auth: &Auth, id: &str) -> (i64, i64, i64) {
        let StockResponse::Balances(rows) = auth.stock_action(StockAction::Read).unwrap() else {
            panic!("stock")
        };
        let row = rows.iter().find(|row| row.product_id == id).unwrap();
        (row.on_hand, row.reserved, row.available)
    }
    #[test]
    fn reserves_across_tables_and_applies_mixed_sales_exactly_once() {
        let dir = tempfile::tempdir().unwrap();
        let db = Arc::new(Database::new(dir.path().to_owned()));
        let auth = Auth::new(db.clone());
        let password = Uuid::new_v4().to_string();
        auth.setup("Fixture", "fixture", &password, &password)
            .unwrap();
        let category = auth
            .catalog_action(CatalogAction::SaveCategory {
                id: None,
                name: "Fixture".into(),
                active: true,
            })
            .unwrap()
            .categories
            .remove(0)
            .id;
        let product = |name: &str, kind, price, opening| {
            auth.catalog_action(CatalogAction::SaveProduct {
                id: None,
                name: name.into(),
                translated_name: None,
                category_id: category.clone(),
                price_minor: price,
                cost_minor: None,
                active: true,
                image: ImageEdit::Keep,
                stock: Some(StockConfig {
                    product_type: kind,
                    opening,
                    minimum: 0,
                    measure_label: String::new(),
                }),
            })
            .unwrap()
            .products
            .into_iter()
            .find(|p| p.name == name)
            .unwrap()
            .id
        };
        let bottle = product("Bottle", ProductType::Stock, 2500, 10);
        let beans = product("Beans", ProductType::Weight, 80000, 2000);
        let coffee = product("Cappuccino", ProductType::Regular, 5000, 0);
        let tables = auth.table_action(TableAction::Read).unwrap();
        let first = Uuid::new_v4().to_string();
        let second = Uuid::new_v4().to_string();
        let line = |id: &str, table: Option<&str>, revision, product: &str, quantity| {
            auth.pos_action(PosAction::Line {
                id: id.into(),
                table_id: table.map(str::to_owned),
                revision,
                product_id: product.into(),
                quantity,
            })
        };
        line(&first, Some(&tables[0].id), 0, &bottle, 4).unwrap();
        line(&second, Some(&tables[1].id), 0, &bottle, 5).unwrap();
        assert_eq!(quantities(&auth, &bottle), (10, 9, 1));
        assert!(matches!(
            line(&Uuid::new_v4().to_string(), None, 0, &bottle, 2),
            Err(AuthError::InsufficientStock)
        ));
        assert!(matches!(
            auth.stock_action(StockAction::Adjust {
                product_id: bottle.clone(),
                operation_id: Uuid::new_v4().to_string(),
                quantity: 8,
                set_balance: true,
                reason: "Count".into()
            }),
            Err(AuthError::InvalidStock)
        ));
        let checkout = || PosAction::Checkout {
            id: first.clone(),
            revision: 1,
            method: Method::Card,
            received_minor: None,
        };
        auth.pos_action(checkout()).unwrap();
        auth.pos_action(checkout()).unwrap();
        assert_eq!(quantities(&auth, &bottle), (6, 5, 1));
        auth.pos_action(PosAction::Cancel {
            id: second,
            revision: 1,
            reason: "Fixture".into(),
        })
        .unwrap();
        assert_eq!(quantities(&auth, &bottle), (6, 0, 6));
        let mixed = Uuid::new_v4().to_string();
        line(&mixed, None, 0, &bottle, 2).unwrap();
        line(&mixed, None, 1, &beans, 250).unwrap();
        let PosResponse::Order(Some(order)) = line(&mixed, None, 2, &coffee, 1).unwrap() else {
            panic!("order")
        };
        assert_eq!(order.totals.subtotal_minor, 30000);
        let PosResponse::Invoice(invoice) = auth
            .pos_action(PosAction::Checkout {
                id: mixed,
                revision: order.revision,
                method: Method::Cash,
                received_minor: Some(30000),
            })
            .unwrap()
        else {
            panic!("invoice")
        };
        assert_eq!(
            invoice
                .lines
                .iter()
                .find(|line| line.name == "Beans")
                .unwrap()
                .total_minor,
            20000
        );
        assert_eq!(quantities(&auth, &bottle), (4, 0, 4));
        assert_eq!(quantities(&auth, &beans), (1750, 0, 1750));
        use crate::pos::InvoiceAdminAction;
        let number = invoice.summary.number;
        let reverse = |delete, restore_stock| InvoiceAdminAction::Reverse {
            number,
            delete,
            reason: "Synthetic return".into(),
            restore_stock,
        };
        assert!(matches!(
            auth.invoice_admin(reverse(false, true), Some("incorrect")),
            Err(AuthError::InvalidCredentials)
        ));
        assert_eq!(auth.net_sales().unwrap(), 40000);
        auth.invoice_admin(reverse(false, false), Some(&password))
            .unwrap();
        auth.invoice_admin(reverse(false, true), Some(&password))
            .unwrap();
        assert_eq!(quantities(&auth, &beans), (1750, 0, 1750));
        assert_eq!(auth.net_sales().unwrap(), 10000);
        auth.invoice_admin(reverse(true, true), Some(&password))
            .unwrap();
        auth.invoice_admin(reverse(true, true), Some(&password))
            .unwrap();
        assert_eq!(quantities(&auth, &bottle), (6, 0, 6));
        assert_eq!(quantities(&auth, &beans), (2000, 0, 2000));
        assert_eq!(auth.net_sales().unwrap(), 10000);
        assert!(matches!(
            auth.pos_action(PosAction::Invoice { number }),
            Err(AuthError::OrderMissing)
        ));
        assert!(auth
            .invoice_admin(InvoiceAdminAction::DeletedInvoice { number }, None)
            .is_ok());
        db.transaction(|tx| {
            assert_eq!(
                tx.query_row("SELECT COUNT(*) FROM payments", [], |r| r.get::<_, i64>(0))?,
                2
            );
            assert_eq!(
                tx.query_row(
                    "SELECT SUM(financial_reversal_minor) FROM invoice_admin_events",
                    [],
                    |r| r.get::<_, i64>(0)
                )?,
                30000
            );
            Ok(())
        })
        .unwrap();
    }
}
