use crate::{
    auth::{audit_entity, Auth, AuthError},
    catalog::valid_text,
    stock::{record, Change, CAP, UNIT},
    Result,
};
use rusqlite::{params, OptionalExtension, Row, Transaction};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

mod archive;
mod finance;
pub(crate) mod monthly;
mod search;
pub use archive::ArchiveRequest;
pub use finance::FinanceRequest;
pub use monthly::MonthlyRequest;

type Reply = Result<std::result::Result<Value, AuthError>>;
const COST_SCALE: i64 = 1_000_000;
const MAX_AMOUNT: i64 = 1_000_000_000;

#[derive(Debug, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum ShopAction {
    Inventory,
    Search {
        query: String,
    },
    SaveItem {
        item: ItemEdit,
    },
    Category {
        expense: bool,
        category: CategoryEdit,
    },
    Adjust {
        id: String,
        operation: String,
        kind: Adjustment,
        quantity: i64,
        reason: String,
    },
    Movements {
        id: String,
    },
    Ingredients {
        product_id: String,
    },
    SaveIngredients {
        product_id: String,
        lines: Vec<Ingredient>,
    },
    Monthly {
        request: monthly::MonthlyRequest,
    },
    Archive {
        request: ArchiveRequest,
    },
    Finance {
        request: FinanceRequest,
    },
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ItemEdit {
    id: Option<String>,
    name: String,
    translated: String,
    unit: String,
    category_id: String,
    notes: String,
    opening: i64,
    minimum: i64,
    package_size: i64,
    active: bool,
    #[serde(default)]
    optional_extra: bool,
    #[serde(default)]
    extra_price_minor: i64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Adjustment {
    Addition,
    Count,
    Damage,
    Waste,
    Expired,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CategoryEdit {
    id: Option<String>,
    name: String,
    translated: String,
    active: bool,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Ingredient {
    item_id: String,
    quantity: i64,
    condition: Condition,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Condition {
    Always,
    DineIn,
    Takeaway,
}

impl Condition {
    fn code(self) -> &'static str {
        match self {
            Self::Always => "always",
            Self::DineIn => "dine_in",
            Self::Takeaway => "takeaway",
        }
    }
}

fn read_rows<P: rusqlite::Params>(
    tx: &Transaction<'_>,
    sql: &str,
    parameters: P,
    map: impl FnMut(&Row<'_>) -> rusqlite::Result<Value>,
) -> Result<Vec<Value>> {
    let mut statement = tx.prepare(sql)?;
    let rows = statement.query_map(parameters, map)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

fn categories(tx: &Transaction<'_>, expense: bool) -> Result<Vec<Value>> {
    let table = if expense {
        "expense_categories"
    } else {
        "inventory_categories"
    };
    read_rows(
        tx,
        &format!("SELECT id,name,translated_name,active FROM {table} ORDER BY name"),
        [],
        |r| {
            Ok(
                json!({"id":r.get::<_,String>(0)?,"name":r.get::<_,String>(1)?,
            "translated":r.get::<_,Option<String>>(2)?,"active":r.get::<_,bool>(3)?}),
            )
        },
    )
}

fn quantity(tx: &Transaction<'_>, id: &str) -> Result<Option<(i64, i64, Option<i64>)>> {
    Ok(tx.query_row("SELECT on_hand,(SELECT COALESCE(SUM(quantity),0) FROM open_stock_requirements WHERE item_id=s.id),average_cost_micro
        FROM inventory_items s WHERE s.id=?1 AND s.deleted_at IS NULL",[id], |r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional()?)
}

fn inventory(tx: &Transaction<'_>, costs: bool) -> Result<Value> {
    let rows=read_rows(tx,"SELECT s.id,COALESCE(p.name,s.name),COALESCE(p.translated_name,s.translated_name),u.symbol,s.category_id,s.notes,
        s.on_hand,(SELECT COALESCE(SUM(quantity),0) FROM open_stock_requirements WHERE item_id=s.id),
        s.minimum,s.active AND COALESCE(p.active,1),s.product_id,s.package_size,CASE WHEN ?1 THEN s.average_cost_micro END,s.active,s.optional_extra,s.extra_price_minor
        FROM inventory_items s JOIN units u ON u.id=s.unit_id LEFT JOIN products p ON p.id=s.product_id
        WHERE s.deleted_at IS NULL ORDER BY s.name,s.id",[costs], |r| {
        let physical=r.get::<_,i64>(6)?;
        let reserved=r.get::<_,i64>(7)?;
        Ok(json!({"id":r.get::<_,String>(0)?,"name":r.get::<_,String>(1)?,"translated":r.get::<_,Option<String>>(2)?,
            "unit":r.get::<_,String>(3)?,"categoryId":r.get::<_,Option<String>>(4)?,"notes":r.get::<_,String>(5)?,
            "physical":physical,"reserved":reserved,"available":physical-reserved,"minimum":r.get::<_,i64>(8)?,
            "active":r.get::<_,bool>(9)?,"productId":r.get::<_,Option<String>>(10)?,"packageSize":r.get::<_,i64>(11)?,
            "averageCostMicro":r.get::<_,Option<i64>>(12)?,"enabled":r.get::<_,bool>(13)?,"optionalExtra":r.get::<_,bool>(14)?,"extraPriceMinor":r.get::<_,i64>(15)?}))
    })?;
    Ok(json!({"items":rows,"categories":categories(tx,false)?}))
}

fn save_category(
    tx: &Transaction<'_>,
    actor: &str,
    expense: bool,
    category: CategoryEdit,
) -> Reply {
    let name = category.name.trim();
    if name.is_empty() || !valid_text(name, 100) || !valid_text(category.translated.trim(), 100) {
        return Ok(Err(AuthError::InvalidProfile));
    }
    let table = if expense {
        "expense_categories"
    } else {
        "inventory_categories"
    };
    let id = category.id.unwrap_or_else(|| Uuid::new_v4().to_string());
    if !category.active
        && !tx.query_row(
            &format!("SELECT EXISTS(SELECT 1 FROM {table} WHERE id=?1)"),
            [&id],
            |r| r.get::<_, bool>(0),
        )?
    {
        return Ok(Err(AuthError::InvalidProfile));
    }
    tx.execute(&format!("INSERT INTO {table}(id,name,translated_name,active) VALUES(?1,?2,NULLIF(?3,''),?4)
        ON CONFLICT(id) DO UPDATE SET name=excluded.name,translated_name=excluded.translated_name,active=excluded.active"),
        params![id,name,category.translated.trim(),category.active])?;
    audit_entity(
        tx,
        actor,
        if expense {
            "expense.category"
        } else {
            "inventory.category"
        },
        &id,
    )?;
    Ok(Ok(json!(categories(tx, expense)?)))
}

fn save_item(tx: &Transaction<'_>, actor: &str, item: ItemEdit) -> Reply {
    let name = item.name.trim();
    if name.is_empty()
        || !valid_text(name, 120)
        || !valid_text(item.translated.trim(), 120)
        || !valid_text(item.notes.trim(), 500)
        || !(0..=CAP).contains(&item.minimum)
        || !(0..=CAP).contains(&item.opening)
        || !(1..=1_000_000).contains(&item.package_size)
        || !(0..=crate::pos::MAX_MINOR).contains(&item.extra_price_minor)
        || !matches!(
            item.unit.as_str(),
            "each" | "bottle" | "can" | "sachet" | "tea_bag" | "g" | "ml"
        )
        || !tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM inventory_categories WHERE id=?1 AND active=1)",
            [&item.category_id],
            |r| r.get::<_, bool>(0),
        )?
    {
        return Ok(Err(AuthError::InvalidStock));
    }
    let optional_extra = item.optional_extra && !matches!(item.unit.as_str(), "g" | "ml");
    let existing = item.id.is_some();
    let id = item.id.unwrap_or_else(|| Uuid::new_v4().to_string());
    if existing {
        if item.opening!=0 || tx.execute("UPDATE inventory_items SET
            name=CASE WHEN product_id IS NULL THEN ?2 ELSE name END,translated_name=NULLIF(?3,''),category_id=?4,
            notes=?5,minimum=?6,package_size=?7,active=?8,optional_extra=?10,extra_price_minor=?11,
            unit_id=(SELECT id FROM units WHERE symbol=?9)
            WHERE id=?1 AND deleted_at IS NULL AND (unit_id=(SELECT id FROM units WHERE symbol=?9)
            OR (?9 IN ('each','bottle','can','sachet','tea_bag') AND EXISTS(
                SELECT 1 FROM units u WHERE u.id=inventory_items.unit_id AND u.symbol IN ('each','bottle','can','sachet','tea_bag')))
            OR (
                NOT EXISTS(SELECT 1 FROM inventory_transactions WHERE inventory_item_id=?1)
                AND NOT EXISTS(SELECT 1 FROM product_ingredients WHERE item_id=?1)
                AND NOT EXISTS(SELECT 1 FROM order_ingredients WHERE item_id=?1)
                AND product_id IS NULL))
            AND (?8 OR NOT EXISTS(SELECT 1 FROM open_stock_requirements WHERE item_id=?1))",
            params![id,name,item.translated.trim(),item.category_id,item.notes.trim(),item.minimum,item.package_size,item.active,item.unit,optional_extra,item.extra_price_minor])?!=1
        {
            return Ok(Err(AuthError::InvalidStock));
        }
    } else {
        tx.execute("INSERT INTO inventory_items(id,unit_id,name,translated_name,category_id,notes,minimum,package_size,active,optional_extra,extra_price_minor)
            VALUES(?1,(SELECT id FROM units WHERE symbol=?2),?3,NULLIF(?4,''),?5,?6,?7,?8,?9,?10,?11)",
            params![id,item.unit,name,item.translated.trim(),item.category_id,item.notes.trim(),item.minimum,item.package_size,item.active,optional_extra,item.extra_price_minor])?;
        if item.opening > 0 {
            record(
                tx,
                Change {
                    item: &id,
                    actor,
                    delta: item.opening,
                    kind: "opening",
                    reason: "opening",
                    operation: &Uuid::new_v4().to_string(),
                    order: None,
                    invoice_line: None,
                },
            )?;
        }
    }
    audit_entity(tx, actor, "inventory.item_saved", &id)?;
    Ok(Ok(inventory(tx, true)?))
}

fn adjustment(
    tx: &Transaction<'_>,
    actor: &str,
    id: &str,
    operation: &str,
    kind: Adjustment,
    amount: i64,
    reason: &str,
) -> Reply {
    if matches!(kind, Adjustment::Waste) && !monthly::owner(tx, actor)? {
        return Ok(Err(AuthError::Forbidden));
    }
    let reason = reason.trim();
    if Uuid::parse_str(operation).is_err()
        || reason.is_empty()
        || !valid_text(reason, 300)
        || !(0..=CAP).contains(&amount)
    {
        return Ok(Err(AuthError::InvalidStock));
    }
    if !tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM inventory_transactions WHERE operation_ref=?1)",
        [operation],
        |r| r.get::<_, bool>(0),
    )? {
        let Some((physical, reserved, cost)) = quantity(tx, id)? else {
            return Ok(Err(AuthError::InvalidStock));
        };
        let (kind, delta) = match kind {
            Adjustment::Addition => ("addition", amount),
            Adjustment::Count => ("adjustment", amount - physical),
            Adjustment::Damage => ("damage", -amount),
            Adjustment::Waste => ("waste", -amount),
            Adjustment::Expired => ("expired", -amount),
        };
        if delta == 0 || !(reserved..=CAP).contains(&(physical + delta)) {
            return Ok(Err(AuthError::InvalidStock));
        }
        record(
            tx,
            Change {
                item: id,
                actor,
                delta,
                kind,
                reason,
                operation,
                order: None,
                invoice_line: None,
            },
        )?;
        if delta < 0 && matches!(kind, "damage" | "waste" | "expired") {
            tx.execute(
                "UPDATE inventory_transactions SET cost_minor=?2 WHERE operation_ref=?1",
                params![operation, priced(cost, -delta)],
            )?;
        }
        audit_entity(tx, actor, "inventory.adjusted", id)?;
    }
    Ok(Ok(inventory(tx, true)?))
}

pub(crate) fn priced(cost: Option<i64>, amount: i64) -> Option<i64> {
    i64::try_from(
        (i128::from(cost?) * i128::from(amount) + i128::from(COST_SCALE) / 2)
            / i128::from(COST_SCALE),
    )
    .ok()
}

fn ingredients(tx: &Transaction<'_>, product: &str) -> Reply {
    let rows=read_rows(tx,"SELECT item_id,quantity,condition FROM product_ingredients WHERE product_id=?1 ORDER BY item_id,condition",
        [product],|r|Ok(json!({"itemId":r.get::<_,String>(0)?,"quantity":r.get::<_,i64>(1)?,"condition":r.get::<_,String>(2)?})))?;
    let mut result = inventory(tx, false)?;
    result["lines"] = json!(rows);
    Ok(Ok(result))
}

fn save_ingredients(tx: &Transaction<'_>, actor: &str, id: &str, lines: &[Ingredient]) -> Reply {
    let Some(product_type) = tx
        .query_row("SELECT product_type FROM products WHERE id=?1", [id], |r| {
            r.get::<_, String>(0)
        })
        .optional()?
    else {
        return Ok(Err(AuthError::ProductUnavailable));
    };
    if lines.len() > 50 || (product_type == "weight" && !lines.is_empty()) {
        return Ok(Err(AuthError::InvalidStock));
    }
    tx.execute("DELETE FROM product_ingredients WHERE product_id=?1", [id])?;
    for line in lines {
        if !(1..=1_000_000).contains(&line.quantity) || tx.execute("INSERT INTO product_ingredients(product_id,item_id,quantity,condition)
            SELECT ?1,id,?3,?4 FROM inventory_items WHERE id=?2 AND active=1 AND deleted_at IS NULL AND NOT EXISTS(SELECT 1 FROM product_stock_links WHERE product_id=?1 AND item_id=?2)
            ON CONFLICT DO NOTHING",params![id,line.item_id,line.quantity,line.condition.code()])?!=1 {
            return Ok(Err(AuthError::InvalidStock));
        }
    }
    audit_entity(tx, actor, "product.ingredients_saved", id)?;
    ingredients(tx, id)
}

pub(crate) fn snapshot(tx: &Transaction<'_>, line: &str, product: &str) -> Result<()> {
    tx.execute(
        "INSERT INTO order_ingredients(line_id,item_id,quantity,condition)
        SELECT ?1,item_id,quantity,condition FROM product_ingredients WHERE product_id=?2",
        params![line, product],
    )?;
    Ok(())
}

pub(crate) fn shortage(tx: &Transaction<'_>, order: &str) -> Result<Option<String>> {
    Ok(tx.query_row("SELECT s.name FROM inventory_items s
        WHERE s.id IN (SELECT item_id FROM open_stock_requirements WHERE order_id=?1)
        AND (s.deleted_at IS NOT NULL OR s.deleted_at IS NOT NULL OR s.active=0 OR s.on_hand<(SELECT SUM(quantity) FROM open_stock_requirements WHERE item_id=s.id))
        ORDER BY s.name LIMIT 1",[order],|r|r.get(0)).optional()?)
}

pub(crate) struct Consumption<'a> {
    pub actor: &'a str,
    pub order: &'a str,
    pub invoice_line: &'a str,
    pub order_line: &'a str,
    pub fallback: Option<i64>,
    pub amount: i64,
    pub weighed: bool,
}

pub(crate) fn consume(tx: &Transaction<'_>, sale: Consumption<'_>) -> Result<Option<i64>> {
    let mut stmt = tx.prepare(
        "SELECT r.item_id,SUM(r.quantity),s.average_cost_micro,r.direct FROM open_stock_requirements r
        JOIN inventory_items s ON s.id=r.item_id WHERE r.line_id=?1 GROUP BY r.item_id,r.direct",
    )?;
    let rows = stmt
        .query_map([sale.order_line], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, Option<i64>>(2)?,
                r.get::<_, bool>(3)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut fully_costed = !rows.is_empty();
    let mut sum = 0;
    for (item, amount, cost, direct) in rows {
        let operation = format!("sale:{}:{item}:{direct}", sale.invoice_line);
        record(
            tx,
            Change {
                item: &item,
                actor: sale.actor,
                delta: -amount,
                kind: "sale",
                reason: "sale",
                operation: &operation,
                order: Some(sale.order),
                invoice_line: Some(sale.invoice_line),
            },
        )?;
        let amount_cost = priced(cost, amount);
        tx.execute(
            "UPDATE inventory_transactions SET cost_minor=?2,cost_per_unit_micro=?3,direct_sale=?4 WHERE operation_ref=?1",
            params![operation, amount_cost, cost, direct],
        )?;
        fully_costed &= amount_cost.is_some();
        sum = i64::checked_add(sum, amount_cost.unwrap_or_default())
            .ok_or(crate::DatabaseError::IntegrityFailure)?;
    }
    Ok(if fully_costed {
        Some(sum)
    } else {
        sale.fallback.map(|cost| {
            let raw = i128::from(cost) * i128::from(sale.amount);
            if sale.weighed {
                ((raw + 500) / 1000) as i64
            } else {
                raw as i64
            }
        })
    })
}

impl Auth {
    pub fn check_shop_export(&self, name: &str) -> std::result::Result<(), AuthError> {
        let required = match name {
            "mk-coffee-monthly.csv" => "",
            "mk-coffee-purchases.csv" => "purchases.read",
            "mk-coffee-expenses.csv" => "expenses.read",
            "mk-coffee-inventory.csv" | "mk-coffee-lowStockReport.csv" => "inventory.read",
            "mk-coffee-cashMovement.csv" => "cash.manage",
            "mk-coffee-profitReport.csv" => "reports.profit.read",
            "mk-coffee-salesReport.csv" | "mk-coffee-productResults.csv" => "reports.sales.read",
            _ => return Err(AuthError::InvalidProfile),
        };
        self.authorized(
            if required.is_empty() {
                &[]
            } else {
                std::slice::from_ref(&required)
            },
            |_, _| Ok(Ok(())),
        )
    }

    pub fn shop_action(&self, action: ShopAction) -> std::result::Result<Value, AuthError> {
        let permission = match &action {
            ShopAction::Inventory | ShopAction::Movements { .. } => "inventory.read",
            ShopAction::Adjust { .. } => "inventory.adjust",
            ShopAction::SaveItem { .. } | ShopAction::Category { expense: false, .. } => {
                "inventory.adjust"
            }
            ShopAction::Category { expense: true, .. } => "expenses.manage",
            ShopAction::Ingredients { .. } | ShopAction::SaveIngredients { .. } => {
                "products.manage"
            }
            ShopAction::Finance { request } => request.permission(),
            ShopAction::Archive { .. } => "cash.manage",
            ShopAction::Monthly { .. } | ShopAction::Search { .. } => "",
        };
        self.authorized(
            if permission.is_empty() {
                &[]
            } else {
                std::slice::from_ref(&permission)
            },
            |tx, actor| {
                tx.execute_batch("SAVEPOINT shop_action")?;
                let result = execute(tx, actor, action)?;
                if result.is_err() {
                    tx.execute_batch("ROLLBACK TO shop_action")?;
                }
                tx.execute_batch("RELEASE shop_action")?;
                Ok(result)
            },
        )
    }
}

fn execute(tx: &Transaction<'_>, actor: &str, action: ShopAction) -> Reply {
    match action {
        ShopAction::Search { query } => search::find(tx, actor, &query),
        ShopAction::Inventory => Ok(Ok(inventory(tx, true)?)),
        ShopAction::SaveItem { item } => save_item(tx, actor, item),
        ShopAction::Category { expense, category } => save_category(tx, actor, expense, category),
        ShopAction::Adjust {
            id,
            operation,
            kind,
            quantity,
            reason,
        } => adjustment(tx, actor, &id, &operation, kind, quantity, &reason),
        ShopAction::Ingredients { product_id } => ingredients(tx, &product_id),
        ShopAction::SaveIngredients { product_id, lines } => {
            save_ingredients(tx, actor, &product_id, &lines)
        }
        ShopAction::Finance { request } => finance::execute(tx, actor, request),
        ShopAction::Archive { request } => archive::execute(tx, actor, request),
        ShopAction::Monthly { request } => monthly::execute(tx, actor, request),
        ShopAction::Movements { id } => {
            let rows=read_rows(tx,"SELECT m.kind,m.quantity_delta_microunits,m.previous_balance,m.resulting_balance,m.reason,
                    m.recorded_at,u.display_name,m.cost_minor FROM inventory_transactions m LEFT JOIN users u ON u.id=m.actor_id
                    WHERE m.inventory_item_id=?1 AND m.kind IS NOT NULL ORDER BY m.rowid DESC LIMIT 200",[id],
                    |r|Ok(json!({"kind":r.get::<_,String>(0)?,"quantity":r.get::<_,i64>(1)?/UNIT,"previous":r.get::<_,i64>(2)?,
                        "resulting":r.get::<_,i64>(3)?,"reason":r.get::<_,String>(4)?,"recordedAt":r.get::<_,String>(5)?,
                        "actor":r.get::<_,Option<String>>(6)?,"cost":r.get::<_,Option<i64>>(7)?})))?;
            Ok(Ok(json!(rows)))
        }
    }
}

#[cfg(test)]
mod tests;
