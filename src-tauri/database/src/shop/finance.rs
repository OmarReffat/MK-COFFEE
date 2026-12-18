use super::*;
use crate::pos::Method;

#[derive(Debug, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum FinanceRequest {
    Purchases {
        from: String,
        to: String,
        search: String,
    },
    Purchase {
        id: String,
        date: String,
        supplier: String,
        reference: String,
        method: Method,
        notes: String,
        lines: Vec<PurchaseLine>,
    },
    CancelPurchase {
        id: String,
        reason: String,
    },
    Expenses {
        from: String,
        to: String,
        search: String,
        category: String,
    },
    Expense {
        id: String,
        date: String,
        category: String,
        method: Method,
        amount: i64,
        description: String,
        notes: String,
        replaces: Option<String>,
        reason: Option<String>,
    },
    CancelExpense {
        id: String,
        reason: String,
    },
    Dashboard {
        from: String,
        to: String,
    },
    Cash {
        id: String,
        date: String,
        kind: CashKind,
        amount: i64,
        invoice: Option<i64>,
        reason: String,
    },
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PurchaseLine {
    item_id: String,
    quantity: i64,
    unit: PurchaseUnit,
    package_size: i64,
    total: i64,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PurchaseUnit {
    Each,
    Pack,
    Box,
    Carton,
    Kg,
    G,
    L,
    Ml,
}
impl PurchaseUnit {
    fn code(self) -> &'static str {
        match self {
            Self::Each => "each",
            Self::Pack => "pack",
            Self::Box => "box",
            Self::Carton => "carton",
            Self::Kg => "kg",
            Self::G => "g",
            Self::L => "l",
            Self::Ml => "ml",
        }
    }
    fn factor(self, base: &str, size: i64) -> Option<i64> {
        match self {
            Self::Each if !matches!(base, "g" | "ml") => Some(1),
            Self::Pack | Self::Box | Self::Carton if (1..=1_000_000).contains(&size) => Some(size),
            Self::Kg if base == "g" => Some(1000),
            Self::L if base == "ml" => Some(1000),
            Self::G if base == "g" => Some(1),
            Self::Ml if base == "ml" => Some(1),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CashKind {
    Opening,
    Addition,
    Withdrawal,
    Closing,
    Refund,
}
impl CashKind {
    fn code(self) -> &'static str {
        match self {
            Self::Opening => "opening",
            Self::Addition => "addition",
            Self::Withdrawal => "withdrawal",
            Self::Closing => "closing",
            Self::Refund => "refund",
        }
    }
}

impl FinanceRequest {
    pub(crate) fn permission(&self) -> &'static str {
        match self {
            Self::Purchases { .. } => "purchases.read",
            Self::Purchase { .. } | Self::CancelPurchase { .. } => "purchases.manage",
            Self::Expenses { .. } => "expenses.read",
            Self::Expense { .. } | Self::CancelExpense { .. } => "expenses.manage",
            Self::Dashboard { .. } => "reports.sales.read",
            Self::Cash { .. } => "cash.manage",
        }
    }
}

fn owner(tx: &Transaction<'_>, actor: &str) -> Result<bool> {
    role_or_permission(tx, actor, "owner", true)
}

fn role_or_permission(tx: &Transaction<'_>, actor: &str, code: &str, role: bool) -> Result<bool> {
    let sql = if role {
        "SELECT EXISTS(SELECT 1 FROM user_roles u JOIN roles r ON r.id=u.role_id WHERE u.user_id=?1 AND r.code=?2)"
    } else {
        "SELECT EXISTS(SELECT 1 FROM user_roles u JOIN role_permissions p ON p.role_id=u.role_id WHERE u.user_id=?1 AND p.permission=?2)"
    };
    Ok(tx.query_row(sql, params![actor, code], |r| r.get(0))?)
}

fn valid_date(tx: &Transaction<'_>, date: &str) -> Result<bool> {
    if date.len() != 10
        || date.as_bytes().get(4) != Some(&b'-')
        || date.as_bytes().get(7) != Some(&b'-')
    {
        return Ok(false);
    }
    Ok(tx.query_row(
        "SELECT date(?1) IS ?1 AND ?1 BETWEEN '1900-01-01' AND '2199-12-31'",
        [date],
        |r| r.get(0),
    )?)
}
fn dates(tx: &Transaction<'_>, from: &str, to: &str) -> Result<bool> {
    Ok(from <= to && valid_date(tx, from)? && valid_date(tx, to)?)
}

struct Purchase<'a> {
    id: &'a str,
    date: &'a str,
    supplier: &'a str,
    reference: &'a str,
    method: Method,
    notes: &'a str,
    lines: &'a [PurchaseLine],
}

fn purchase(tx: &Transaction<'_>, actor: &str, input: Purchase<'_>) -> Reply {
    let Purchase {
        id,
        date,
        supplier,
        reference,
        method,
        notes,
        lines,
    } = input;
    if Uuid::parse_str(id).is_err()
        || !valid_date(tx, date)?
        || !valid_text(supplier.trim(), 120)
        || !valid_text(reference.trim(), 120)
        || !valid_text(notes.trim(), 500)
        || lines.is_empty()
        || lines.len() > 100
    {
        return Ok(Err(AuthError::InvalidProfile));
    }
    if tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM purchases WHERE id=?1)",
        [id],
        |r| r.get::<_, bool>(0),
    )? {
        return Ok(Ok(json!(id)));
    }
    let supplier_id = Uuid::new_v4().to_string();
    tx.execute(
        "INSERT INTO suppliers(id,name) VALUES(?1,?2)",
        params![supplier_id, supplier.trim()],
    )?;
    tx.execute("INSERT INTO purchases(id,supplier_id,business_date,recorded_at,currency,reference,method,notes,actor_id)
        VALUES(?1,?2,?3,strftime('%Y-%m-%dT%H:%M:%fZ','now'),'EGP',?4,?5,?6,?7)",
        params![id,supplier_id,date,reference.trim(),method.code(),notes.trim(),actor])?;
    let mut seen = std::collections::HashSet::new();
    for line in lines {
        if !(1..=CAP).contains(&line.quantity)
            || !(0..=MAX_AMOUNT).contains(&line.total)
            || !seen.insert(&line.item_id)
        {
            return Ok(Err(AuthError::InvalidStock));
        }
        let Some((name, base)) = tx
            .query_row(
                "SELECT s.name,u.symbol FROM inventory_items s JOIN units u ON u.id=s.unit_id
            WHERE s.id=?1 AND s.active=1 AND s.deleted_at IS NULL",
                [&line.item_id],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
            )
            .optional()?
        else {
            return Ok(Err(AuthError::InvalidStock));
        };
        let Some(factor) = line.unit.factor(&base, line.package_size) else {
            return Ok(Err(AuthError::InvalidStock));
        };
        let Some((physical, _, cost)) = quantity(tx, &line.item_id)? else {
            return Ok(Err(AuthError::InvalidStock));
        };
        let Some(units) = line
            .quantity
            .checked_mul(factor)
            .filter(|n| physical + *n <= CAP)
        else {
            return Ok(Err(AuthError::InvalidStock));
        };
        let line_id = Uuid::new_v4().to_string();
        tx.execute("INSERT INTO purchase_items(id,purchase_id,inventory_item_id,quantity_microunits,total_minor,package_unit,
            packages,package_size,item_name,prior_cost_micro) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
            params![line_id,id,line.item_id,units*UNIT,line.total,line.unit.code(),line.quantity,factor,name,cost])?;
        let operation = format!("purchase:{line_id}");
        record(
            tx,
            Change {
                item: &line.item_id,
                actor,
                delta: units,
                kind: "purchase",
                reason: "purchase",
                operation: &operation,
                order: None,
                invoice_line: None,
            },
        )?;
        tx.execute("UPDATE inventory_transactions SET purchase_item_id=?2,cost_minor=?3 WHERE operation_ref=?1",
            params![operation,line_id,line.total])?;
        let scale = i128::from(COST_SCALE);
        let total = i128::from(physical + units);
        let average = if physical == 0 || cost.is_some() {
            Some(
                ((i128::from(physical) * i128::from(cost.unwrap_or_default())
                    + i128::from(line.total) * scale
                    + total / 2)
                    / total) as i64,
            )
        } else {
            None
        };
        tx.execute(
            "UPDATE inventory_items SET average_cost_micro=?2 WHERE id=?1",
            params![line.item_id, average],
        )?;
    }
    audit_entity(tx, actor, "purchase.created", id)?;
    Ok(Ok(json!(id)))
}

fn cancel_purchase(tx: &Transaction<'_>, actor: &str, id: &str, reason: &str) -> Reply {
    if !owner(tx, actor)? {
        return Ok(Err(AuthError::Forbidden));
    }
    if reason.trim().is_empty() || !valid_text(reason.trim(), 300) {
        return Ok(Err(AuthError::InvalidReason));
    }
    let Some(cancelled) = tx
        .query_row(
            "SELECT cancelled_at IS NOT NULL FROM purchases WHERE id=?1 AND method IS NOT NULL",
            [id],
            |r| r.get::<_, bool>(0),
        )
        .optional()?
    else {
        return Ok(Err(AuthError::InvalidProfile));
    };
    if cancelled {
        return Ok(Ok(json!(id)));
    }
    let mut stmt=tx.prepare("SELECT id,inventory_item_id,quantity_microunits/1000000,total_minor,prior_cost_micro FROM purchase_items WHERE purchase_id=?1")?;
    let rows = stmt
        .query_map([id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, i64>(3)?,
                r.get::<_, Option<i64>>(4)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (line, item, units, total, prior) in rows {
        let Some((physical, reserved, cost)) = quantity(tx, &item)? else {
            return Ok(Err(AuthError::InvalidStock));
        };
        let remaining = physical - units;
        if remaining < reserved {
            return Ok(Err(AuthError::InsufficientStock));
        }
        let operation = format!("purchase-return:{line}");
        record(
            tx,
            Change {
                item: &item,
                actor,
                delta: -units,
                kind: "purchase_reversal",
                reason: reason.trim(),
                operation: &operation,
                order: None,
                invoice_line: None,
            },
        )?;
        tx.execute("UPDATE inventory_transactions SET purchase_item_id=?2,cost_minor=?3 WHERE operation_ref=?1",params![operation,line,total])?;
        let restored = if remaining == 0 {
            prior
        } else {
            cost.and_then(|micro| {
                let value = i128::from(physical) * i128::from(micro)
                    - i128::from(total) * i128::from(COST_SCALE);
                (value >= 0)
                    .then_some(((value + i128::from(remaining) / 2) / i128::from(remaining)) as i64)
            })
        };
        tx.execute(
            "UPDATE inventory_items SET average_cost_micro=?2 WHERE id=?1",
            params![item, restored],
        )?;
    }
    cancel(tx, actor, "purchases", id, reason)?;
    Ok(Ok(json!(id)))
}

fn cancel(tx: &Transaction<'_>, actor: &str, table: &str, id: &str, reason: &str) -> Result<bool> {
    let updated=tx.execute(&format!("UPDATE {table} SET cancelled_at=strftime('%Y-%m-%dT%H:%M:%fZ','now'),
        cancelled_by=?2,cancellation_reason=?3 WHERE id=?1 AND method IS NOT NULL AND cancelled_at IS NULL"),params![id,actor,reason.trim()])?;
    if updated == 1 {
        audit_entity(
            tx,
            actor,
            if table == "purchases" {
                "purchase.cancelled"
            } else {
                "expense.cancelled"
            },
            id,
        )?;
    }
    Ok(updated == 1)
}

fn purchases(tx: &Transaction<'_>, from: &str, to: &str, search: &str) -> Reply {
    let mut rows = read_rows(
        tx,
        "SELECT p.id,p.business_date,s.name,p.reference,p.method,p.notes,p.cancelled_at,
        (SELECT SUM(total_minor) FROM purchase_items WHERE purchase_id=p.id),p.cancellation_reason
        FROM purchases p JOIN suppliers s ON s.id=p.supplier_id
        WHERE p.method IS NOT NULL AND p.business_date BETWEEN ?1 AND ?2 AND
        (instr(lower(s.name),lower(?3))>0 OR instr(lower(p.reference),lower(?3))>0 OR ?3='')
        ORDER BY p.business_date DESC,p.recorded_at DESC",
        params![from, to, search],
        |r| {
            Ok(json!({
        "id":r.get::<_,String>(0)?,"date":r.get::<_,String>(1)?,"supplier":r.get::<_,String>(2)?,
        "reference":r.get::<_,String>(3)?,"method":r.get::<_,String>(4)?,"notes":r.get::<_,String>(5)?,
        "cancelledAt":r.get::<_,Option<String>>(6)?,"amount":r.get::<_,i64>(7)?,"reason":r.get::<_,Option<String>>(8)?}))
        },
    )?;
    let total = rows
        .iter()
        .filter(|row| row["cancelledAt"].is_null())
        .filter_map(|row| row["amount"].as_i64())
        .sum::<i64>();
    for row in &mut rows {
        let id = row["id"].as_str().unwrap_or_default();
        row["lines"]=json!(read_rows(tx,"SELECT item_name,packages,package_unit,package_size,quantity_microunits/1000000,total_minor
            FROM purchase_items WHERE purchase_id=?1 ORDER BY rowid",[id],|r|Ok(json!({
            "name":r.get::<_,String>(0)?,"packages":r.get::<_,i64>(1)?,"unit":r.get::<_,String>(2)?,
            "packageSize":r.get::<_,i64>(3)?,"quantity":r.get::<_,i64>(4)?,"amount":r.get::<_,i64>(5)?})))?);
    }
    Ok(Ok(json!({"rows":rows,"total":total})))
}

fn expenses(tx: &Transaction<'_>, from: &str, to: &str, search: &str, category: &str) -> Reply {
    let rows=read_rows(tx,"SELECT e.id,e.business_date,c.name,c.translated_name,e.method,e.description,e.notes,e.amount_minor,e.cancelled_at,u.display_name,e.cancellation_reason,e.category_id
        FROM expenses e JOIN expense_categories c ON c.id=e.category_id LEFT JOIN users u ON u.id=e.actor_id
        WHERE e.method IS NOT NULL AND e.business_date BETWEEN ?1 AND ?2 AND
        (e.category_id=?4 OR ?4='') AND (instr(lower(e.description),lower(?3))>0 OR instr(lower(e.notes),lower(?3))>0 OR ?3='')
        ORDER BY e.business_date DESC,e.recorded_at DESC",params![from,to,search,category],|r|Ok(json!({
        "id":r.get::<_,String>(0)?,"date":r.get::<_,String>(1)?,"name":r.get::<_,String>(2)?,"translated":r.get::<_,Option<String>>(3)?,
        "method":r.get::<_,String>(4)?,"description":r.get::<_,String>(5)?,"notes":r.get::<_,String>(6)?,
        "amount":r.get::<_,i64>(7)?,"cancelledAt":r.get::<_,Option<String>>(8)?,"actor":r.get::<_,Option<String>>(9)?,"reason":r.get::<_,Option<String>>(10)?,"categoryId":r.get::<_,Option<String>>(11)?})))?;
    let total = rows
        .iter()
        .filter(|row| row["cancelledAt"].is_null())
        .filter_map(|row| row["amount"].as_i64())
        .sum::<i64>();
    Ok(Ok(
        json!({"rows":rows,"total":total,"categories":categories(tx,true)?}),
    ))
}

pub(super) fn execute(tx: &Transaction<'_>, actor: &str, request: FinanceRequest) -> Reply {
    match request {
        FinanceRequest::Purchases { from, to, search } if dates(tx, &from, &to)? => {
            purchases(tx, &from, &to, &search)
        }
        FinanceRequest::Purchase {
            id,
            date,
            supplier,
            reference,
            method,
            notes,
            lines,
        } => purchase(
            tx,
            actor,
            Purchase {
                id: &id,
                date: &date,
                supplier: &supplier,
                reference: &reference,
                method,
                notes: &notes,
                lines: &lines,
            },
        ),
        FinanceRequest::CancelPurchase { id, reason } => cancel_purchase(tx, actor, &id, &reason),
        FinanceRequest::Expenses {
            from,
            to,
            search,
            category,
        } if dates(tx, &from, &to)? => expenses(tx, &from, &to, &search, &category),
        FinanceRequest::Expense {
            id,
            date,
            category,
            method,
            amount,
            description,
            notes,
            replaces,
            reason,
        } => {
            if !valid_date(tx, &date)?
                || Uuid::parse_str(&id).is_err()
                || !(1..=MAX_AMOUNT).contains(&amount)
                || description.trim().is_empty()
                || !valid_text(description.trim(), 300)
                || !valid_text(notes.trim(), 500)
            {
                return Ok(Err(AuthError::InvalidProfile));
            }
            if tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM expenses WHERE id=?1)",
                [&id],
                |r| r.get::<_, bool>(0),
            )? {
                return Ok(Ok(json!(id)));
            }
            if let Some(previous) = replaces.as_deref() {
                if !owner(tx, actor)? {
                    return Ok(Err(AuthError::Forbidden));
                }
                let why = reason.as_deref().unwrap_or_default().trim();
                if why.is_empty() || !valid_text(why, 300) {
                    return Ok(Err(AuthError::InvalidReason));
                }
                if !cancel(tx, actor, "expenses", previous, why)? {
                    return Ok(Err(AuthError::InvalidProfile));
                }
            }
            if tx.execute("INSERT INTO expenses(id,category_id,name,business_date,recorded_at,currency,amount_minor,method,description,notes,actor_id,replaces_id)
                SELECT ?1,id,?5,?2,strftime('%Y-%m-%dT%H:%M:%fZ','now'),'EGP',?3,?4,?5,?6,?7,?9
                FROM expense_categories WHERE id=?8 AND active=1",
                params![id,date,amount,method.code(),description.trim(),notes.trim(),actor,category,replaces])?!=1 {return Ok(Err(AuthError::InvalidProfile));}
            audit_entity(tx, actor, "expense.created", &id)?;
            Ok(Ok(json!(id)))
        }
        FinanceRequest::CancelExpense { id, reason } => {
            if !owner(tx, actor)? {
                return Ok(Err(AuthError::Forbidden));
            }
            if reason.trim().is_empty() || !valid_text(reason.trim(), 300) {
                return Ok(Err(AuthError::InvalidReason));
            }
            cancel(tx, actor, "expenses", &id, &reason)?;
            Ok(Ok(json!(id)))
        }
        FinanceRequest::Dashboard { from, to } if dates(tx, &from, &to)? => {
            dashboard(tx, actor, &from, &to)
        }
        FinanceRequest::Cash {
            id,
            date,
            kind,
            amount,
            invoice,
            reason,
        } => cash(
            tx,
            actor,
            CashInput {
                id: &id,
                date: &date,
                kind,
                amount,
                invoice,
                reason: &reason,
            },
        ),
        _ => Ok(Err(AuthError::InvalidProfile)),
    }
}

const CASH_MOVEMENTS: &str = "
    SELECT i.business_date day,p.received_at recorded,'sale' kind,p.amount_minor amount
    FROM payments p JOIN invoices i ON i.id=p.invoice_id WHERE p.pos=1 AND p.method='cash'
    UNION ALL SELECT p.business_date,p.recorded_at,'purchase',-l.total_minor
    FROM purchases p JOIN purchase_items l ON l.purchase_id=p.id WHERE p.method='cash'
    UNION ALL SELECT date(p.cancelled_at,'localtime'),p.cancelled_at,'purchase_reversal',l.total_minor
    FROM purchases p JOIN purchase_items l ON l.purchase_id=p.id WHERE p.method='cash' AND p.cancelled_at IS NOT NULL
    UNION ALL SELECT business_date,recorded_at,'expense',-amount_minor FROM expenses WHERE method='cash'
    UNION ALL SELECT date(cancelled_at,'localtime'),cancelled_at,'expense_reversal',amount_minor
    FROM expenses WHERE method='cash' AND cancelled_at IS NOT NULL
    UNION ALL SELECT business_date,recorded_at,kind,CASE WHEN kind IN ('withdrawal','refund') THEN -amount_minor ELSE amount_minor END
    FROM shop_cash_events WHERE kind IN ('addition','withdrawal','refund')
    UNION ALL SELECT business_date,recorded_at,'monthly_settlement',amount_minor FROM monthly_settlements WHERE method='cash'
";

fn cash_at(tx: &Transaction<'_>, date: &str, inclusive: bool) -> Result<i64> {
    let anchor = tx
        .query_row(
            "SELECT business_date,kind,amount_minor,recorded_at FROM shop_cash_events
        WHERE (kind='closing' AND business_date<?1) OR (kind='opening' AND business_date<=?1)
        ORDER BY business_date DESC, recorded_at DESC LIMIT 1",
            [date],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, i64>(2)?,
                    row.get::<_, String>(3)?,
                ))
            },
        )
        .optional()?
        .unwrap_or_else(|| ("1900-01-01".into(), "opening".into(), 0, String::new()));
    let movement = tx.query_row(
        &format!(
            "WITH m AS ({CASH_MOVEMENTS}) SELECT COALESCE(SUM(amount),0) FROM m WHERE
        (day>?1 OR (day=?1 AND (?2='opening' OR recorded>?3))) AND (day<?4 OR (?5 AND day=?4))"
        ),
        params![anchor.0, anchor.1, anchor.3, date, inclusive],
        |row| row.get::<_, i64>(0),
    )?;
    anchor
        .2
        .checked_add(movement)
        .ok_or(crate::DatabaseError::IntegrityFailure)
}

fn cash_balance(tx: &Transaction<'_>, from: &str, to: &str) -> Result<Value> {
    let opening = cash_at(tx, from, false)?;
    let expected = cash_at(tx, to, true)?;
    let (received,paid):(i64,i64)=tx.query_row(&format!("WITH m AS ({CASH_MOVEMENTS})
        SELECT COALESCE(SUM(MAX(amount,0)),0),COALESCE(SUM(-MIN(amount,0)),0) FROM m WHERE day BETWEEN ?1 AND ?2"),
        params![from,to],|r|Ok((r.get(0)?,r.get(1)?)))?;
    let actual = tx
        .query_row(
            "SELECT amount_minor,expected_minor FROM shop_cash_events WHERE business_date=?1 AND kind='closing'",
            [to],
            |r| Ok((r.get::<_, i64>(0)?,r.get::<_,Option<i64>>(1)?)),
        )
        .optional()?;
    let movements = read_rows(
        tx,
        &format!(
            "WITH m AS ({CASH_MOVEMENTS}) SELECT day,kind,SUM(amount) FROM m
        WHERE day BETWEEN ?1 AND ?2 GROUP BY day,kind ORDER BY day DESC,kind"
        ),
        params![from, to],
        |r| {
            Ok(
                json!({"date":r.get::<_,String>(0)?,"kind":r.get::<_,String>(1)?,"amount":r.get::<_,i64>(2)?}),
            )
        },
    )?;
    Ok(
        json!({"opening":opening,"received":received,"paid":paid,"expected":expected,"actual":actual.map(|row|row.0),
        "difference":actual.map(|(counted,at_close)|counted-at_close.unwrap_or(expected)),"net":received-paid,"movements":movements}),
    )
}

struct CashInput<'a> {
    id: &'a str,
    date: &'a str,
    kind: CashKind,
    amount: i64,
    invoice: Option<i64>,
    reason: &'a str,
}
fn cash(tx: &Transaction<'_>, actor: &str, input: CashInput<'_>) -> Reply {
    let CashInput {
        id,
        date,
        kind,
        mut amount,
        invoice,
        reason,
    } = input;
    if !owner(tx, actor)? {
        return Ok(Err(AuthError::Forbidden));
    }
    if Uuid::parse_str(id).is_err()
        || !valid_date(tx, date)?
        || !(0..=MAX_AMOUNT).contains(&amount)
        || reason.trim().is_empty()
        || !valid_text(reason.trim(), 300)
    {
        return Ok(Err(AuthError::InvalidProfile));
    }
    if tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM shop_cash_events WHERE id=?1)",
        [id],
        |r| r.get::<_, bool>(0),
    )? {
        return Ok(Ok(json!(id)));
    }
    let mut invoice_id = None;
    match kind {
        CashKind::Refund => {
            let Some((key,total))=tx.query_row("SELECT i.id,p.amount_minor FROM invoices i JOIN payments p ON p.invoice_id=i.id
                WHERE i.number=?1 AND i.business_date<=?2 AND p.method='cash' AND p.pos=1 AND p.amount_minor>0
                AND i.status IN ('cancelled','deleted') AND NOT EXISTS(SELECT 1 FROM shop_cash_events WHERE invoice_id=i.id)",
                params![invoice,date],|r|Ok((r.get::<_,String>(0)?,r.get::<_,i64>(1)?))).optional()?
            else {return Ok(Err(AuthError::InvalidPayment));};
            invoice_id = Some(key);
            amount = total;
        }
        CashKind::Addition | CashKind::Withdrawal if amount == 0 => {
            return Ok(Err(AuthError::InvalidPayment))
        }
        CashKind::Opening
            if tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM shop_cash_events WHERE kind IN ('opening','closing'))",
                [],
                |r| r.get::<_, bool>(0),
            )? =>
        {
            return Ok(Err(AuthError::InvalidPayment))
        }
        _ => {}
    }
    let expected = if matches!(kind, CashKind::Closing) {
        Some(cash_at(tx, date, true)?)
    } else {
        None
    };
    if tx.execute("INSERT INTO shop_cash_events(id,business_date,kind,amount_minor,actor_id,invoice_id,reason,expected_minor)
        VALUES(?1,?2,?3,?4,?5,?6,?7,?8) ON CONFLICT DO NOTHING",params![id,date,kind.code(),amount,actor,invoice_id,reason.trim(),expected])?!=1 {
        return Ok(Err(AuthError::InvalidPayment));
    }
    audit_entity(tx, actor, "cash.recorded", id)?;
    Ok(Ok(json!(id)))
}

fn dashboard(tx: &Transaction<'_>, actor: &str, from: &str, to: &str) -> Reply {
    let profit = role_or_permission(tx, actor, "reports.profit.read", false)?;
    let show_deleted = owner(tx, actor)?;
    let (gross,discounts,sales,count,cancelled,deleted):(i64,i64,i64,i64,i64,i64)=tx.query_row(
        "SELECT COALESCE(SUM(subtotal_minor),0),COALESCE(SUM(discount_minor),0),
        COALESCE(SUM(total_minor) FILTER(WHERE status='paid'),0),COUNT(*) FILTER(WHERE status='paid'),
        COALESCE(SUM(total_minor) FILTER(WHERE status='cancelled'),0),COALESCE(SUM(total_minor) FILTER(WHERE status='deleted'),0)
        FROM invoices WHERE monthly_user_id IS NULL AND number IS NOT NULL AND business_date BETWEEN ?1 AND ?2 AND (?3 OR status<>'deleted')",params![from,to,show_deleted],
        |r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?,r.get(5)?)))?;
    let (spent,operating):(i64,i64)=tx.query_row("SELECT
        (SELECT COALESCE(SUM(l.total_minor),0) FROM purchases p JOIN purchase_items l ON l.purchase_id=p.id
         WHERE p.method IS NOT NULL AND p.cancelled_at IS NULL AND p.business_date BETWEEN ?1 AND ?2),
        (SELECT COALESCE(SUM(amount_minor),0) FROM expenses WHERE method IS NOT NULL AND cancelled_at IS NULL AND business_date BETWEEN ?1 AND ?2)",
        params![from,to],|r|Ok((r.get(0)?,r.get(1)?)))?;
    let (cogs, unknown, waste, unrecovered, unknown_loss): (i64, i64, i64, i64, i64) = if profit {
        tx.query_row("WITH losses AS (
            SELECT m.cost_minor value FROM inventory_transactions m
            WHERE m.kind IN ('waste','damage','expired') AND date(m.recorded_at,'localtime') BETWEEN ?1 AND ?2
        ), reversed AS (
            SELECT CASE WHEN COUNT(m.id)=0 THEN l.checkout_cost_minor
                WHEN SUM(x.id IS NULL)=0 THEN 0
                WHEN SUM(x.id IS NULL)=COUNT(m.id) THEN l.checkout_cost_minor
                WHEN COUNT(m.cost_minor)=COUNT(m.id) THEN SUM(CASE WHEN x.id IS NULL THEN m.cost_minor ELSE 0 END)
            END value
            FROM invoices i JOIN invoice_items l ON l.invoice_id=i.id
            LEFT JOIN inventory_transactions m ON m.invoice_item_id=l.id AND m.kind='sale'
            LEFT JOIN inventory_transactions x ON x.operation_ref='return:'||m.id
            WHERE i.status IN ('cancelled','deleted') AND i.business_date BETWEEN ?1 AND ?2 GROUP BY l.id
        )
        SELECT COALESCE(SUM(l.checkout_cost_minor),0),COUNT(*)-COUNT(l.checkout_cost_minor),
            (SELECT COALESCE(SUM(value),0) FROM losses),(SELECT COALESCE(SUM(value),0) FROM reversed),
            (SELECT COUNT(*)-COUNT(value) FROM losses)+(SELECT COUNT(*)-COUNT(value) FROM reversed)
        FROM invoices i JOIN invoice_items l ON l.invoice_id=i.id
        WHERE i.monthly_user_id IS NULL AND i.status='paid' AND i.number IS NOT NULL AND i.business_date BETWEEN ?1 AND ?2",
        params![from,to],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?)))?
    } else {
        (0, 0, 0, 0, 0)
    };
    let trend=read_rows(tx,"SELECT CASE WHEN ?1=?2 THEN strftime('%H:00',issued_at,'localtime') ELSE business_date END slot,
        SUM(total_minor) FROM invoices WHERE monthly_user_id IS NULL AND number IS NOT NULL AND status='paid' AND business_date BETWEEN ?1 AND ?2
        GROUP BY slot ORDER BY slot",params![from,to],|r|Ok(json!({"label":r.get::<_,String>(0)?,"amount":r.get::<_,i64>(1)?})))?;
    let methods = read_rows(
        tx,
        "SELECT p.method,SUM(p.amount_minor) FROM invoices i JOIN payments p ON p.invoice_id=i.id
        WHERE i.monthly_user_id IS NULL AND i.status='paid' AND p.pos=1 AND i.business_date BETWEEN ?1 AND ?2 GROUP BY p.method",
        params![from, to],
        |r| Ok(json!({"label":r.get::<_,String>(0)?,"amount":r.get::<_,i64>(1)?})),
    )?;
    let products=read_rows(tx,"SELECT l.name_snapshot,l.translated_snapshot,l.sale_measure,SUM(l.quantity_microunits/1000000),
        SUM(l.total_minor),CASE WHEN ?3 AND COUNT(*)=COUNT(l.checkout_cost_minor) THEN SUM(l.checkout_cost_minor) END,l.category_snapshot,
        CASE WHEN ?3 AND COUNT(*)=COUNT(l.checkout_cost_minor) AND COUNT(*)=COUNT(l.checkout_net_minor)
          THEN SUM(l.checkout_net_minor-l.checkout_cost_minor) END
        FROM invoices i JOIN invoice_items l ON l.invoice_id=i.id
        WHERE i.monthly_user_id IS NULL AND i.status='paid' AND i.number IS NOT NULL AND i.business_date BETWEEN ?1 AND ?2
        GROUP BY l.name_snapshot,l.translated_snapshot,l.sale_measure,l.category_snapshot ORDER BY SUM(l.total_minor) DESC LIMIT 200",
        params![from,to,profit],|r|Ok(json!({"name":r.get::<_,String>(0)?,"translated":r.get::<_,Option<String>>(1)?,
            "unit":r.get::<_,String>(2)?,"quantity":r.get::<_,i64>(3)?,"amount":r.get::<_,i64>(4)?,
            "cost":r.get::<_,Option<i64>>(5)?,"category":r.get::<_,Option<String>>(6)?,"profit":r.get::<_,Option<i64>>(7)?})))?;
    let shop=read_rows(tx,"SELECT
        (SELECT COUNT(*) FROM cafe_tables WHERE active=1 AND out_of_service=0 AND id NOT IN (SELECT table_id FROM orders WHERE table_id IS NOT NULL AND status='open')),
        (SELECT COUNT(*) FROM orders WHERE status='open' AND table_id IS NOT NULL),
        (SELECT COUNT(*) FROM orders WHERE status='open' AND table_id IS NULL)",
        [],|r|Ok(json!({"available":r.get::<_,i64>(0)?,"occupied":r.get::<_,i64>(1)?,"takeaway":r.get::<_,i64>(2)?})))?;
    let stock = if role_or_permission(tx, actor, "inventory.read", false)? {
        Some(inventory(tx, profit)?)
    } else {
        None
    };
    let stock_value = if profit {
        let mut cost_rows =
            tx.prepare("SELECT on_hand,average_cost_micro FROM inventory_items WHERE on_hand>0")?;
        let mut total = Some(0_i128);
        for row in cost_rows.query_map([], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, Option<i64>>(1)?))
        })? {
            let (physical, cost) = row?;
            total = total
                .zip(cost)
                .map(|(total, cost)| total + i128::from(physical) * i128::from(cost));
        }
        total.and_then(|value| {
            i64::try_from((value + i128::from(COST_SCALE) / 2) / i128::from(COST_SCALE)).ok()
        })
    } else {
        None
    };
    let stock_categories = read_rows(tx,"SELECT c.name,c.translated_name,u.symbol,SUM(s.on_hand),SUM(s.on_hand-COALESCE(r.reserved,0)),COUNT(*)
        FROM inventory_items s JOIN units u ON u.id=s.unit_id LEFT JOIN inventory_categories c ON c.id=s.category_id
        LEFT JOIN (SELECT item_id,SUM(quantity) reserved FROM open_stock_requirements GROUP BY item_id) r ON r.item_id=s.id
        GROUP BY c.id,u.symbol ORDER BY c.name,u.symbol",[],|r|Ok(json!({"name":r.get::<_,Option<String>>(0)?,
            "translated":r.get::<_,Option<String>>(1)?,"unit":r.get::<_,String>(2)?,"physical":r.get::<_,i64>(3)?,
            "available":r.get::<_,i64>(4)?,"count":r.get::<_,i64>(5)?})))?;
    let sales_categories=read_rows(tx,"SELECT COALESCE(l.category_snapshot,''),SUM(l.total_minor)
        FROM invoices i JOIN invoice_items l ON l.invoice_id=i.id WHERE i.monthly_user_id IS NULL AND i.status='paid' AND i.number IS NOT NULL
        AND i.business_date BETWEEN ?1 AND ?2 GROUP BY l.category_snapshot ORDER BY SUM(l.total_minor) DESC",
        params![from,to],|r|Ok(json!({"label":r.get::<_,String>(0)?,"amount":r.get::<_,i64>(1)?})))?;
    let activity=read_rows(tx,"SELECT action,recorded_at,entity_id FROM audit_events
        WHERE date(recorded_at,'localtime') BETWEEN ?1 AND ?2 AND
        ((?3 AND action LIKE 'purchase.%') OR (?4 AND action LIKE 'expense.%') OR (?5 AND action='inventory.adjusted')
        OR (?6 AND action IN ('invoice.cancelled','invoice.deleted','cash.recorded')))
        ORDER BY recorded_at DESC,rowid DESC LIMIT 12",params![from,to,
            role_or_permission(tx,actor,"purchases.read",false)?,role_or_permission(tx,actor,"expenses.read",false)?,
            stock.is_some(),show_deleted],|r|Ok(json!({"action":r.get::<_,String>(0)?,"date":r.get::<_,String>(1)?,
                "id":r.get::<_,Option<String>>(2)?})))?;
    let sales_modes=read_rows(tx,"SELECT CASE WHEN table_number IS NULL THEN 'takeaway' ELSE 'dine_in' END,SUM(total_minor)
        FROM invoices WHERE monthly_user_id IS NULL AND status='paid' AND number IS NOT NULL AND business_date BETWEEN ?1 AND ?2 GROUP BY table_number IS NULL",
        params![from,to],|r|Ok(json!({"label":r.get::<_,String>(0)?,"amount":r.get::<_,i64>(1)?})))?;
    let recent=read_rows(tx,"SELECT number,issued_at,status,total_minor FROM invoices
        WHERE number IS NOT NULL AND (?3 OR status<>'deleted') AND business_date BETWEEN ?1 AND ?2 ORDER BY number DESC LIMIT 10",
        params![from,to,show_deleted],|r|Ok(json!({"number":r.get::<_,i64>(0)?,"date":r.get::<_,String>(1)?,
            "status":r.get::<_,String>(2)?,"amount":r.get::<_,i64>(3)?})))?;
    let previous:i64=tx.query_row("SELECT COALESCE(SUM(total_minor),0) FROM invoices WHERE monthly_user_id IS NULL AND status='paid' AND number IS NOT NULL
        AND business_date BETWEEN date(?1,printf('-%d days',julianday(?2)-julianday(?1)+1)) AND date(?1,'-1 day')",
        params![from,to],|r|r.get(0))?;
    Ok(Ok(
        json!({"sales":sales,"gross":gross,"discounts":discounts,"count":count,"cancelled":cancelled,
        "deleted":show_deleted.then_some(deleted),"purchases":spent,"expenses":operating,"previousSales":previous,
        "knownCogs":profit.then_some(cogs),"unknownCosts":profit.then_some(unknown),"unknownLosses":profit.then_some(unknown_loss),
        "grossProfit":(profit && unknown==0).then_some(sales-cogs),"netProfit":(profit && unknown==0 && unknown_loss==0).then_some(sales-cogs-operating-waste-unrecovered),
        "waste":profit.then_some(waste),"unrecovered":profit.then_some(unrecovered),
        "trend":trend,"methods":methods,"modes":sales_modes,"products":products,"shop":shop.first(),"stock":stock,"recent":recent,
        "activity":activity,"salesCategories":sales_categories,"stockCategories":if stock.is_some(){stock_categories}else{Vec::new()},
        "stockValue":stock_value,"unpaid":crate::pos::unpaid_total(tx)?,
        "averageInvoice":if count==0{0}else{(sales+count/2)/count},
        "cash":if role_or_permission(tx,actor,"cash.manage",false)? {Some(cash_balance(tx,from,to)?)} else {None}}),
    ))
}
