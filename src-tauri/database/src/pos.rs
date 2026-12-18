use crate::{
    auth::{audit_entity, Auth, AuthError},
    catalog::valid_text,
};
use rusqlite::{params, OptionalExtension, Row, Transaction};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

const EXTRA_LIMIT: i64 = 10;
pub(crate) const MAX_MINOR: i64 = 9_000_000_000_000;
use crate::shop;
use crate::stock::{self, UNIT};
const MAX_LINES: usize = 250;
const INVOICE_PAGE: i64 = 25;

#[derive(Debug, Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DiscountKind {
    None,
    Fixed,
    Percent,
}

impl DiscountKind {
    fn code(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Fixed => "fixed",
            Self::Percent => "percent",
        }
    }
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Method {
    Cash,
    Card,
    Electronic,
}

impl Method {
    pub(crate) fn code(self) -> &'static str {
        match self {
            Self::Cash => "cash",
            Self::Card => "card",
            Self::Electronic => "electronic",
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum PosAction {
    View {
        table_id: Option<String>,
        order_id: Option<String>,
    },
    OpenOrders,
    Line {
        id: String,
        table_id: Option<String>,
        revision: i64,
        product_id: String,
        quantity: i64,
    },
    Availability {
        id: String,
        table_id: Option<String>,
        revision: i64,
        product_id: String,
        quantity: i64,
    },
    Fulfillment {
        id: String,
        revision: i64,
        table_id: Option<String>,
    },
    ExtraOptions,
    Extra {
        id: String,
        revision: i64,
        item_id: String,
        quantity: i64,
    },
    Note {
        id: String,
        revision: i64,
        note: String,
    },
    Discount {
        id: String,
        revision: i64,
        kind: DiscountKind,
        value: i64,
    },
    Cancel {
        id: String,
        revision: i64,
        reason: String,
    },
    MonthlyCheckout {
        id: String,
        revision: i64,
        user_id: String,
    },
    MonthlyQuote {
        id: String,
        revision: i64,
    },
    Checkout {
        id: String,
        revision: i64,
        method: Method,
        received_minor: Option<i64>,
    },
    Invoices {
        number: Option<i64>,
        date: Option<String>,
        method: Option<Method>,
        before: Option<i64>,
    },
    Invoice {
        number: i64,
    },
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Totals {
    pub subtotal_minor: i64,
    pub discount_minor: i64,
    pub total_minor: i64,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Line {
    pub product_id: Option<String>,
    pub name: String,
    pub translated_name: Option<String>,
    pub quantity: i64,
    pub unit_price_minor: i64,
    pub total_minor: i64,
    pub measure: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Extra {
    id: String,
    name: String,
    unit: String,
    quantity: i64,
    unit_price_minor: i64,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Order {
    pub id: String,
    pub table_id: Option<String>,
    pub table_name: Option<String>,
    pub table_number: Option<i64>,
    pub opened_at: String,
    pub note: String,
    pub revision: i64,
    pub discount_kind: String,
    pub discount_value: i64,
    pub lines: Vec<Line>,
    pub extras: Vec<Extra>,
    pub totals: Totals,
    #[serde(skip)]
    status: String,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct InvoiceSummary {
    pub number: i64,
    pub issued_at: String,
    pub cashier_name: String,
    pub table_number: Option<i64>,
    pub table_name: Option<String>,
    pub method: String,
    pub total_minor: i64,
    pub status: String,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Invoice {
    #[serde(flatten)]
    pub summary: InvoiceSummary,
    pub subtotal_minor: i64,
    pub discount_minor: i64,
    pub received_minor: Option<i64>,
    pub change_minor: Option<i64>,
    pub lines: Vec<Line>,
    pub administration: Vec<InvoiceEvent>,
}

#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum PosResponse {
    Order(Option<Order>),
    Orders(Vec<Order>),
    Invoice(Invoice),
    History(Vec<InvoiceSummary>),
    ExtraOptions(Vec<Extra>),
    Shortage(Option<String>),
    MonthlyQuote(i64),
}

fn totals(lines: &[Line], extras: &[Extra], kind: &str, value: i64) -> Result<Totals, AuthError> {
    let subtotal = lines.iter().try_fold(0_i64, |sum, line| {
        sum.checked_add(line.total_minor)
            .filter(|n| *n <= MAX_MINOR)
            .ok_or(AuthError::TotalLimit)
    })?;
    let subtotal = extras.iter().try_fold(subtotal, |sum, extra| {
        line_amount(extra.quantity, extra.unit_price_minor, "unit").and_then(|amount| {
            sum.checked_add(amount)
                .filter(|n| *n <= MAX_MINOR)
                .ok_or(AuthError::TotalLimit)
        })
    })?;
    let discount = match kind {
        "none" if value == 0 => 0,
        "fixed" if (0..=subtotal).contains(&value) => value,
        "percent" if (0..=10_000).contains(&value) => {
            ((i128::from(subtotal) * i128::from(value) + 5_000) / 10_000) as i64
        }
        _ => return Err(AuthError::InvalidDiscount),
    };
    Ok(Totals {
        subtotal_minor: subtotal,
        discount_minor: discount,
        total_minor: subtotal - discount,
    })
}

fn line_amount(quantity: i64, price: i64, measure: &str) -> Result<i64, AuthError> {
    let total = i128::from(quantity) * i128::from(price);
    let total = if measure == "gram" {
        (total + 500) / 1000
    } else {
        total
    };
    i64::try_from(total)
        .ok()
        .filter(|n| (0..=MAX_MINOR).contains(n))
        .ok_or(AuthError::TotalLimit)
}

fn order(tx: &Transaction<'_>, id: &str) -> crate::Result<Result<Order, AuthError>> {
    let record = tx.query_row(
        "SELECT o.status,o.table_id,t.label,t.number,o.opened_at,COALESCE(o.note,''),o.revision,o.discount_kind,o.discount_value
         FROM orders o LEFT JOIN cafe_tables t ON t.id=o.table_id WHERE o.id=?1 AND o.status<>'legacy'",
        [id], |r| Ok(Order {
            id:id.to_owned(),status:r.get(0)?,table_id:r.get(1)?,table_name:r.get(2)?,table_number:r.get(3)?,opened_at:r.get(4)?,
            note:r.get(5)?,revision:r.get(6)?,discount_kind:r.get(7)?,discount_value:r.get(8)?,
            lines:Vec::new(),extras:Vec::new(),totals:Totals { subtotal_minor:0,discount_minor:0,total_minor:0 },
        }),
    ).optional()?;
    let Some(mut record) = record else {
        return Ok(Err(AuthError::OrderMissing));
    };
    let mut stmt = tx.prepare("SELECT v.product_id,i.pos_name,i.pos_translated_name,i.quantity_microunits,i.unit_price_minor,i.sale_measure
        FROM order_items i JOIN product_variants v ON v.id=i.variant_id WHERE i.order_id=?1 ORDER BY i.rowid")?;
    let mut rows = stmt.query([id])?;
    while let Some(r) = rows.next()? {
        let quantity = r.get::<_, i64>(3)? / UNIT;
        let price = r.get(4)?;
        let measure: String = r.get(5)?;
        let amount = match line_amount(quantity, price, &measure) {
            Ok(amount) => amount,
            Err(error) => return Ok(Err(error)),
        };
        record.lines.push(Line {
            product_id: r.get(0)?,
            name: r.get(1)?,
            translated_name: r.get(2)?,
            quantity,
            unit_price_minor: price,
            total_minor: amount,
            measure,
        });
    }
    let mut extras = tx.prepare("SELECT e.item_id,s.name,u.symbol,e.quantity,e.unit_price_minor FROM order_extras e
        JOIN inventory_items s ON s.id=e.item_id JOIN units u ON u.id=s.unit_id WHERE e.order_id=?1 ORDER BY s.name")?;
    record.extras = extras
        .query_map([id], extra_row)?
        .collect::<rusqlite::Result<_>>()?;
    match totals(
        &record.lines,
        &record.extras,
        &record.discount_kind,
        record.discount_value,
    ) {
        Ok(totals) => {
            record.totals = totals;
            Ok(Ok(record))
        }
        Err(error) => Ok(Err(error)),
    }
}

fn extra_row(row: &Row<'_>) -> rusqlite::Result<Extra> {
    Ok(Extra {
        id: row.get(0)?,
        name: row.get(1)?,
        unit: row.get(2)?,
        quantity: row.get(3)?,
        unit_price_minor: row.get(4)?,
    })
}

pub(crate) fn unpaid_total(tx: &Transaction<'_>) -> crate::Result<i64> {
    let mut query = tx.prepare("SELECT id FROM orders WHERE status='open'")?;
    let ids = query.query_map([], |r| r.get::<_, String>(0))?;
    let mut total = 0_i64;
    for id in ids {
        let row = order(tx, &id?)?.map_err(|_| crate::DatabaseError::IntegrityFailure)?;
        total = total
            .checked_add(row.totals.total_minor)
            .ok_or(crate::DatabaseError::IntegrityFailure)?;
    }
    Ok(total)
}

pub(crate) fn table_order(tx: &Transaction<'_>, table_id: &str) -> crate::Result<Option<String>> {
    Ok(tx
        .query_row(
            "SELECT id FROM orders WHERE table_id=?1 AND status='open'",
            [table_id],
            |r| r.get(0),
        )
        .optional()?)
}

pub(crate) fn table_activity(
    tx: &Transaction<'_>,
    table_id: &str,
) -> crate::Result<Option<(i64, String)>> {
    let Some(id) = table_order(tx, table_id)? else {
        return Ok(None);
    };
    let active = order(tx, &id)?.map_err(|_| crate::DatabaseError::IntegrityFailure)?;
    Ok(Some((active.totals.total_minor, active.opened_at)))
}

fn table_available(tx: &Transaction<'_>, table_id: &str) -> crate::Result<bool> {
    Ok(tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM cafe_tables WHERE id=?1 AND active=1 AND out_of_service=0)",
        [table_id],
        |r| r.get(0),
    )?)
}

fn open_order(
    tx: &Transaction<'_>,
    id: &str,
    revision: i64,
) -> crate::Result<Result<Order, AuthError>> {
    Ok(order(tx, id)?.and_then(|order| {
        if order.status != "open" {
            Err(AuthError::OrderClosed)
        } else if order.revision != revision {
            Err(AuthError::StaleOrder)
        } else {
            Ok(order)
        }
    }))
}

fn changed(tx: &Transaction<'_>, id: &str) -> crate::Result<Result<PosResponse, AuthError>> {
    tx.execute("UPDATE orders SET revision=revision+1 WHERE id=?1", [id])?;
    Ok(order(tx, id)?.map(|record| PosResponse::Order(Some(record))))
}

struct LineChange {
    id: String,
    table_id: Option<String>,
    revision: i64,
    product_id: String,
    quantity: i64,
}

fn line_changed(tx: &Transaction<'_>, id: &str) -> crate::Result<Result<PosResponse, AuthError>> {
    if shop::shortage(tx, id)?.is_some() {
        return Ok(Err(AuthError::InsufficientStock));
    }
    changed(tx, id)
}

fn set_line(
    tx: &Transaction<'_>,
    actor: &str,
    change: LineChange,
) -> crate::Result<Result<PosResponse, AuthError>> {
    let LineChange {
        id,
        table_id,
        revision,
        product_id,
        quantity,
    } = change;
    if !(0..=1_000_000).contains(&quantity)
        || Uuid::parse_str(&id).is_err()
        || Uuid::parse_str(&product_id).is_err()
    {
        return Ok(Err(AuthError::InvalidQuantity));
    }
    let product_type: Option<String> = tx
        .query_row(
            "SELECT product_type FROM products WHERE id=?1",
            [&product_id],
            |r| r.get(0),
        )
        .optional()?;
    if quantity > 9999 && product_type.as_deref() != Some("weight") {
        return Ok(Err(AuthError::InvalidQuantity));
    }
    match open_order(tx, &id, revision)? {
        Ok(current) => {
            if current.table_id != table_id {
                return Ok(Err(AuthError::StaleOrder));
            }
            if let Some(existing) = current
                .lines
                .iter()
                .find(|line| line.product_id.as_deref() == Some(product_id.as_str()))
            {
                if quantity == 0 {
                    tx.execute("DELETE FROM order_items WHERE order_id=?1 AND variant_id IN (SELECT id FROM product_variants WHERE product_id=?2 AND pos_unit=1)",params![id,product_id])?;
                    tx.execute(
                        "DELETE FROM order_extras WHERE order_id=?1
                        AND NOT EXISTS(SELECT 1 FROM order_items WHERE order_id=?1)",
                        [&id],
                    )?;
                } else {
                    if quantity > existing.quantity && !tx.query_row(
                        "SELECT EXISTS(SELECT 1 FROM products p JOIN product_categories c ON c.id=p.category_id
                         WHERE p.id=?1 AND p.active=1 AND p.deleted_at IS NULL AND c.active=1)", [&product_id], |r|r.get::<_,bool>(0),
                    )? { return Ok(Err(AuthError::ProductUnavailable)); }
                    tx.execute("UPDATE order_items SET quantity_microunits=?1 WHERE order_id=?2 AND variant_id IN (SELECT id FROM product_variants WHERE product_id=?3 AND pos_unit=1)",params![quantity*UNIT,id,product_id])?;
                }
                return line_changed(tx, &id);
            }
            if current.lines.len() >= MAX_LINES || quantity == 0 {
                return Ok(Err(AuthError::InvalidQuantity));
            }
        }
        Err(AuthError::OrderMissing) if revision == 0 && quantity > 0 => {
            if let Some(table) = &table_id {
                if !table_available(tx, table)? {
                    return Ok(Err(AuthError::InactiveTable));
                }
                if table_order(tx, table)?.is_some() {
                    return Ok(Err(AuthError::OccupiedTable));
                }
            }
            tx.execute("INSERT INTO orders(id,table_id,opened_at,status,opened_by) VALUES(?1,?2,strftime('%Y-%m-%dT%H:%M:%fZ','now'),'open',?3)",params![id,table_id,actor])?;
            audit_entity(tx, actor, "order.opened", &id)?;
        }
        Err(error) => return Ok(Err(error)),
    }
    let line_id = Uuid::new_v4().to_string();
    let added = tx.execute(
        "INSERT INTO order_items(id,order_id,variant_id,quantity_microunits,unit_price_minor,pos_name,pos_translated_name,pos_unit_cost,sale_measure)
         SELECT ?1,?2,v.id,?3,v.price_minor,p.name,p.translated_name,p.cost_minor,CASE WHEN p.product_type='weight' THEN 'gram' ELSE 'unit' END
         FROM product_variants v JOIN products p ON p.id=v.product_id JOIN product_categories c ON c.id=p.category_id
         WHERE p.id=?4 AND v.pos_unit=1 AND p.active=1 AND p.deleted_at IS NULL AND c.active=1",
        params![line_id,id,quantity*UNIT,product_id],
    )?;
    if added == 0 {
        return Ok(Err(AuthError::ProductUnavailable));
    }
    shop::snapshot(tx, &line_id, &product_id)?;
    line_changed(tx, &id)
}

const INVOICE_SELECT: &str =
    "SELECT i.number,i.issued_at,i.cashier_name,i.table_number,i.table_name,COALESCE(p.method,'monthly'),
    i.total_minor,i.subtotal_minor,i.discount_minor,p.cash_received_minor,p.cash_change_minor,i.id,i.status
    FROM invoices i LEFT JOIN payments p ON p.invoice_id=i.id AND p.pos=1";

fn summary(r: &Row<'_>) -> rusqlite::Result<InvoiceSummary> {
    Ok(InvoiceSummary {
        number: r.get(0)?,
        issued_at: r.get(1)?,
        cashier_name: r.get(2)?,
        table_number: r.get(3)?,
        table_name: r.get(4)?,
        method: r.get(5)?,
        total_minor: r.get(6)?,
        status: r.get(12)?,
    })
}

fn invoice(tx: &Transaction<'_>, number: i64) -> crate::Result<Result<Invoice, AuthError>> {
    let result = tx
        .query_row(
            &format!("{INVOICE_SELECT} WHERE i.number=?1"),
            [number],
            |r| {
                let header = Invoice {
                    summary: summary(r)?,
                    subtotal_minor: r.get(7)?,
                    discount_minor: r.get(8)?,
                    received_minor: r.get(9)?,
                    change_minor: r.get(10)?,
                    lines: Vec::new(),
                    administration: Vec::new(),
                };
                Ok((header, r.get::<_, String>(11)?))
            },
        )
        .optional()?;
    let Some((mut result, id)) = result else {
        return Ok(Err(AuthError::OrderMissing));
    };
    let mut query = tx.prepare(
        "SELECT name_snapshot,translated_snapshot,quantity_microunits,unit_price_minor,total_minor,sale_measure
         FROM invoice_items WHERE invoice_id=?1 ORDER BY rowid",
    )?;
    result.lines = query
        .query_map([&id], |r| {
            Ok(Line {
                product_id: None,
                name: r.get(0)?,
                translated_name: r.get(1)?,
                quantity: r.get::<_, i64>(2)? / UNIT,
                unit_price_minor: r.get(3)?,
                total_minor: r.get(4)?,
                measure: r.get(5)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    let mut events=tx.prepare("SELECT action,actor_name,reason,restored_stock,financial_reversal_minor,recorded_at FROM invoice_admin_events WHERE invoice_id=?1 ORDER BY rowid")?;
    result.administration = events
        .query_map([&id], |r| {
            Ok(InvoiceEvent {
                action: r.get(0)?,
                actor_name: r.get(1)?,
                reason: r.get(2)?,
                restored_stock: r.get(3)?,
                financial_reversal_minor: r.get(4)?,
                recorded_at: r.get(5)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(Ok(result))
}

fn monthly_cost(
    tx: &Transaction<'_>,
    line: &str,
    fallback: Option<i64>,
    quantity: i64,
) -> crate::Result<Option<i64>> {
    let mut stmt = tx.prepare(
        "SELECT SUM(r.quantity),s.average_cost_micro FROM open_stock_requirements r
        JOIN inventory_items s ON s.id=r.item_id WHERE r.line_id=?1 GROUP BY r.item_id,r.direct",
    )?;
    let mut rows = stmt.query([line])?;
    let mut cost = 0_i64;
    let mapped: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM open_stock_requirements WHERE line_id=?1 AND direct=1
           UNION ALL SELECT 1 FROM order_ingredients i JOIN order_items l ON l.id=i.line_id
           JOIN orders o ON o.id=l.order_id WHERE l.id=?1
           AND (i.condition='always' OR (i.condition='takeaway' AND o.table_id IS NULL)
              OR (i.condition='dine_in' AND o.table_id IS NOT NULL)))",
        [line],
        |row| row.get(0),
    )?;
    while let Some(row) = rows.next()? {
        let Some(value) = shop::priced(row.get(1)?, row.get(0)?) else {
            return Ok(None);
        };
        cost = cost
            .checked_add(value)
            .ok_or(crate::DatabaseError::IntegrityFailure)?;
    }
    Ok(if mapped {
        Some(cost)
    } else {
        fallback.and_then(|v| v.checked_mul(quantity)?.checked_add(cost))
    })
}

fn monthly_total(tx: &Transaction<'_>, id: &str) -> crate::Result<Option<i64>> {
    let mut stmt = tx.prepare(
        "SELECT id,pos_unit_cost,quantity_microunits/1000000 FROM order_items WHERE order_id=?1
        UNION ALL SELECT 'extra:'||order_id||':'||item_id,NULL,quantity FROM order_extras WHERE order_id=?1",
    )?;
    let mut rows = stmt.query([id])?;
    let mut total = 0_i64;
    while let Some(row) = rows.next()? {
        let line: String = row.get(0)?;
        let Some(cost) = monthly_cost(tx, &line, row.get(1)?, row.get(2)?)? else {
            return Ok(None);
        };
        total = total
            .checked_add(cost)
            .ok_or(crate::DatabaseError::IntegrityFailure)?;
    }
    Ok(Some(total))
}

#[derive(Clone, Copy)]
enum Tender<'a> {
    Retail(Method, Option<i64>),
    Monthly(&'a str),
}

fn checkout(
    tx: &Transaction<'_>,
    actor: &str,
    id: &str,
    revision: i64,
    tender: Tender<'_>,
) -> crate::Result<Result<PosResponse, AuthError>> {
    let previous: Option<i64> = tx
        .query_row(
            "SELECT number FROM invoices WHERE order_id=?1 AND number IS NOT NULL",
            [id],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(previous) = previous {
        let billed: Option<String> = tx.query_row(
            "SELECT monthly_user_id FROM invoices WHERE number=?1",
            [previous],
            |r| r.get(0),
        )?;
        if billed.as_deref()
            != match tender {
                Tender::Monthly(user) => Some(user),
                Tender::Retail(..) => None,
            }
        {
            return Ok(Err(AuthError::OrderClosed));
        }
        return Ok(invoice(tx, previous)?.and_then(|invoice| {
            if invoice.summary.status == "deleted" {
                Err(AuthError::OrderClosed)
            } else {
                Ok(PosResponse::Invoice(invoice))
            }
        }));
    }

    let current = match open_order(tx, id, revision)? {
        Ok(current) => current,
        Err(error) => return Ok(Err(error)),
    };
    if current.lines.is_empty() {
        return Ok(Err(AuthError::EmptyOrder));
    }
    if current.extras.iter().map(|item| item.quantity).sum::<i64>() > EXTRA_LIMIT
        || current
            .extras
            .iter()
            .any(|item| matches!(item.unit.as_str(), "g" | "ml"))
    {
        return Ok(Err(AuthError::ExtraLimit));
    }
    if shop::shortage(tx, id)?.is_some() {
        return Ok(Err(AuthError::InsufficientStock));
    }
    let (due, subtotal, discount, monthly_user, payment) = match tender {
        Tender::Monthly(user) => {
            if !tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM monthly_accounts a JOIN users u ON u.id=a.user_id
                WHERE a.user_id=?1 AND a.enabled=1 AND u.active=1)",
                [user],
                |r| r.get::<_, bool>(0),
            )? {
                return Ok(Err(AuthError::InvalidPayment));
            }
            let Some(total) = monthly_total(tx, id)? else {
                return Ok(Err(AuthError::MissingCost));
            };
            if total > MAX_MINOR {
                return Ok(Err(AuthError::TotalLimit));
            }
            (total, total, 0, Some(user), None)
        }
        Tender::Retail(method, received) => {
            let due = current.totals.total_minor;
            let change = match (method, received) {
                (Method::Cash, Some(cash)) if (0..=MAX_MINOR).contains(&cash) => {
                    if cash < due {
                        return Ok(Err(AuthError::InsufficientCash));
                    }
                    Some(cash - due)
                }
                (Method::Card | Method::Electronic, None) => None,
                _ => return Ok(Err(AuthError::InvalidPayment)),
            };
            (
                due,
                current.totals.subtotal_minor,
                current.totals.discount_minor,
                None,
                Some((method, received, change)),
            )
        }
    };
    let last: i64 = tx.query_row("SELECT COALESCE(MAX(number),0) FROM invoices", [], |r| {
        r.get(0)
    })?;
    let Some(number) = last.checked_add(1).filter(|n| *n <= MAX_MINOR) else {
        return Ok(Err(AuthError::TotalLimit));
    };
    let invoice_id = Uuid::new_v4().to_string();
    tx.execute(
        "INSERT INTO invoices(id,order_id,business_date,issued_at,currency,total_minor,number,subtotal_minor,discount_minor,cashier_id,cashier_name,table_number,table_name,monthly_user_id)
         SELECT ?1,?2,date('now','localtime'),strftime('%Y-%m-%dT%H:%M:%fZ','now'),'EGP',?3,?4,?5,?6,id,display_name,?8,?9,?10 FROM users WHERE id=?7",
        params![invoice_id,id,due,number,subtotal,discount,actor,current.table_number,current.table_name,monthly_user],
    )?;
    if let Some((method, received, change)) = payment {
        tx.execute("INSERT INTO payments(id,invoice_id,amount_minor,method,received_at,cash_received_minor,cash_change_minor,pos)
        VALUES(?1,?2,?3,?4,strftime('%Y-%m-%dT%H:%M:%fZ','now'),?5,?6,1)",
        params![Uuid::new_v4().to_string(),invoice_id,due,method.code(),received,change])?;
    }
    let mut source = tx.prepare(
        "SELECT i.variant_id,i.pos_name,i.pos_translated_name,i.quantity_microunits,i.unit_price_minor,i.pos_unit_cost,i.sale_measure,i.id,c.name
         FROM order_items i JOIN product_variants v ON v.id=i.variant_id
         JOIN products p ON p.id=v.product_id LEFT JOIN product_categories c ON c.id=p.category_id WHERE i.order_id=?1 ORDER BY i.rowid")?;
    let mut rows = source.query([id])?;
    let mut cumulative = 0_i64;
    let discount = |subtotal| -> i64 {
        if current.totals.subtotal_minor == 0 {
            return 0;
        }
        let divisor = i128::from(current.totals.subtotal_minor);
        ((i128::from(subtotal) * i128::from(current.totals.discount_minor) + divisor / 2) / divisor)
            as i64
    };

    while let Some(r) = rows.next()? {
        let quantity = r.get::<_, i64>(3)?;
        let mut price = r.get::<_, i64>(4)?;
        let measure: String = r.get(6)?;
        let total = if monthly_user.is_some() {
            let Some(cost) = monthly_cost(tx, &r.get::<_, String>(7)?, r.get(5)?, quantity / UNIT)?
            else {
                return Ok(Err(AuthError::MissingCost));
            };
            let units = quantity / UNIT;
            price = ((i128::from(cost) * if measure == "gram" { 1000 } else { 1 }
                + i128::from(units) / 2)
                / i128::from(units)) as i64;
            cost
        } else {
            line_amount(quantity / UNIT, price, &measure)
                .map_err(|_| crate::DatabaseError::IntegrityFailure)?
        };
        let line_id = Uuid::new_v4().to_string();
        tx.execute("INSERT INTO invoice_items(id,invoice_id,variant_id,name_snapshot,translated_snapshot,unit_snapshot,
            quantity_microunits,unit_price_minor,total_minor,historical_cost_minor,sale_measure) VALUES(?1,?2,?3,?4,?5,?10,?6,?7,?8,?9,?11)",
            params![line_id,invoice_id,r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,Option<String>>(2)?,
                quantity,price,total,r.get::<_,Option<i64>>(5)?,if measure=="gram"{"g"}else{"each"},measure])?;
        let cost = shop::consume(
            tx,
            shop::Consumption {
                actor,
                order: id,
                invoice_line: &line_id,
                order_line: &r.get::<_, String>(7)?,
                fallback: r.get(5)?,
                amount: quantity / UNIT,
                weighed: measure == "gram",
            },
        )?;
        let prior = discount(cumulative);
        cumulative += total;
        let net = if monthly_user.is_some() {
            total
        } else {
            total - (discount(cumulative) - prior)
        };
        tx.execute("UPDATE invoice_items SET checkout_cost_minor=?2,category_snapshot=?3,checkout_net_minor=?4 WHERE id=?1",
            params![line_id,if monthly_user.is_some(){Some(total)}else{cost},r.get::<_,Option<String>>(8)?,net])?;
    }
    for extra in current.extras {
        let stock_line = format!("extra:{id}:{}", extra.id);
        let line_id = Uuid::new_v4().to_string();
        let total = if monthly_user.is_some() {
            let Some(cost) = monthly_cost(tx, &stock_line, None, extra.quantity)? else {
                return Ok(Err(AuthError::MissingCost));
            };
            cost
        } else {
            line_amount(extra.quantity, extra.unit_price_minor, "unit")
                .map_err(|_| crate::DatabaseError::IntegrityFailure)?
        };
        let price = if monthly_user.is_some() {
            (total + extra.quantity / 2) / extra.quantity
        } else {
            extra.unit_price_minor
        };
        let prior = discount(cumulative);
        cumulative += total;
        let net = if monthly_user.is_some() {
            total
        } else {
            total - (discount(cumulative) - prior)
        };
        tx.execute("INSERT INTO invoice_items(id,invoice_id,name_snapshot,unit_snapshot,quantity_microunits,
            unit_price_minor,total_minor,checkout_net_minor,category_snapshot)
            VALUES(?1,?2,?3,?4,?5,?6,?7,?8,(SELECT c.name FROM inventory_items s
                LEFT JOIN inventory_categories c ON c.id=s.category_id WHERE s.id=?9))",
            params![line_id,invoice_id,extra.name,extra.unit,extra.quantity * UNIT,price,total,net,extra.id])?;
        let cost = shop::consume(
            tx,
            shop::Consumption {
                actor,
                order: id,
                invoice_line: &line_id,
                order_line: &stock_line,
                fallback: None,
                amount: extra.quantity,
                weighed: false,
            },
        )?;
        tx.execute(
            "UPDATE invoice_items SET checkout_cost_minor=?2 WHERE id=?1",
            params![line_id, cost],
        )?;
    }
    tx.execute(
        "UPDATE orders SET status='completed',revision=revision+1 WHERE id=?1",
        [id],
    )?;
    audit_entity(tx, actor, "order.checkout", &invoice_id)?;
    Ok(invoice(tx, number)?.map(PosResponse::Invoice))
}

fn execute(
    tx: &Transaction<'_>,
    actor: &str,
    action: PosAction,
) -> crate::Result<Result<PosResponse, AuthError>> {
    match action {
        PosAction::View { table_id, order_id } => {
            if let Some(id) = order_id {
                return Ok(order(tx, &id)?.and_then(|order| {
                    if order.status == "open" {
                        Ok(PosResponse::Order(Some(order)))
                    } else {
                        Err(AuthError::OrderClosed)
                    }
                }));
            }
            if let Some(table) = table_id {
                if let Some(id) = table_order(tx, &table)? {
                    return Ok(order(tx, &id)?.map(|o| PosResponse::Order(Some(o))));
                }
                if !table_available(tx, &table)? {
                    return Ok(Err(AuthError::InactiveTable));
                }
            }
            Ok(Ok(PosResponse::Order(None)))
        }
        PosAction::OpenOrders => {
            let mut query =
                tx.prepare("SELECT id FROM orders WHERE status='open' ORDER BY opened_at DESC,id")?;
            let mut result = Vec::new();
            for id in query.query_map([], |r| r.get::<_, String>(0))? {
                match order(tx, &id?)? {
                    Ok(order) => result.push(order),
                    Err(error) => return Ok(Err(error)),
                }
            }
            Ok(Ok(PosResponse::Orders(result)))
        }
        PosAction::Line {
            id,
            table_id,
            revision,
            product_id,
            quantity,
        } => set_line(
            tx,
            actor,
            LineChange {
                id,
                table_id,
                revision,
                product_id,
                quantity,
            },
        ),
        PosAction::Availability {
            id,
            table_id,
            revision,
            product_id,
            quantity,
        } => {
            tx.execute_batch("SAVEPOINT availability")?;
            let result = set_line(
                tx,
                actor,
                LineChange {
                    id: id.clone(),
                    table_id,
                    revision,
                    product_id,
                    quantity,
                },
            )?;
            let shortage = if matches!(result, Err(AuthError::InsufficientStock)) {
                shop::shortage(tx, &id)?
            } else {
                None
            };
            tx.execute_batch("ROLLBACK TO availability; RELEASE availability")?;
            Ok(Ok(PosResponse::Shortage(shortage)))
        }
        PosAction::Fulfillment {
            id,
            revision,
            table_id,
        } => {
            let current = match open_order(tx, &id, revision)? {
                Ok(order) => order,
                Err(error) => return Ok(Err(error)),
            };
            if current.table_id == table_id {
                return Ok(Ok(PosResponse::Order(Some(current))));
            }
            if let Some(table) = &table_id {
                if !table_available(tx, table)? {
                    return Ok(Err(AuthError::InactiveTable));
                }
                if table_order(tx, table)?.is_some() {
                    return Ok(Err(AuthError::OccupiedTable));
                }
            }
            tx.execute(
                "UPDATE orders SET table_id=?2 WHERE id=?1",
                params![id, table_id],
            )?;
            audit_entity(tx, actor, "order.fulfillment", &id)?;
            line_changed(tx, &id)
        }
        PosAction::ExtraOptions => {
            let mut stmt=tx.prepare("SELECT s.id,s.name,u.symbol,0,s.extra_price_minor FROM inventory_items s JOIN units u ON u.id=s.unit_id
                WHERE s.active=1 AND s.deleted_at IS NULL AND s.optional_extra=1 AND u.symbol IN ('each','bottle','can','sachet','tea_bag') ORDER BY s.name")?;
            let rows = stmt
                .query_map([], extra_row)?
                .collect::<rusqlite::Result<_>>()?;
            Ok(Ok(PosResponse::ExtraOptions(rows)))
        }
        PosAction::Extra {
            id,
            revision,
            item_id,
            quantity,
        } => {
            let current = match open_order(tx, &id, revision)? {
                Ok(order) => order,
                Err(error) => return Ok(Err(error)),
            };
            if current.lines.is_empty() || quantity < 0 {
                return Ok(Err(AuthError::InvalidQuantity));
            }
            let other_units = current
                .extras
                .iter()
                .filter(|extra| extra.id != item_id)
                .map(|extra| extra.quantity)
                .sum::<i64>();
            if quantity > 0 && quantity > EXTRA_LIMIT - other_units {
                return Ok(Err(AuthError::ExtraLimit));
            }
            if quantity==0 {
                tx.execute("DELETE FROM order_extras WHERE order_id=?1 AND item_id=?2",params![id,item_id])?;
            } else if tx.execute("INSERT INTO order_extras(order_id,item_id,quantity,unit_price_minor) SELECT ?1,id,?3,extra_price_minor FROM inventory_items
                WHERE id=?2 AND active=1 AND deleted_at IS NULL AND optional_extra=1 AND unit_id IN (SELECT id FROM units WHERE symbol IN ('each','bottle','can','sachet','tea_bag'))
                ON CONFLICT(order_id,item_id) DO UPDATE SET quantity=excluded.quantity",params![id,item_id,quantity])?!=1 {
                return Ok(Err(AuthError::InvalidStock));
            }
            line_changed(tx, &id)
        }
        PosAction::Note { id, revision, note } => {
            if let Err(error) = open_order(tx, &id, revision)? {
                return Ok(Err(error));
            }
            if !valid_text(note.trim(), 300) {
                return Ok(Err(AuthError::InvalidReason));
            }
            tx.execute(
                "UPDATE orders SET note=?1 WHERE id=?2",
                params![note.trim(), id],
            )?;
            changed(tx, &id)
        }
        PosAction::Discount {
            id,
            revision,
            kind,
            value,
        } => {
            if let Err(error) = open_order(tx, &id, revision)? {
                return Ok(Err(error));
            }
            tx.execute(
                "UPDATE orders SET discount_kind=?1,discount_value=?2 WHERE id=?3 AND ?2>=0",
                params![kind.code(), value, id],
            )?;
            if value < 0 {
                return Ok(Err(AuthError::InvalidDiscount));
            }
            audit_entity(tx, actor, "order.discount", &id)?;
            changed(tx, &id)
        }
        PosAction::Cancel {
            id,
            revision,
            reason,
        } => {
            if let Err(error) = open_order(tx, &id, revision)? {
                return Ok(Err(error));
            }
            let reason = reason.trim();
            if reason.is_empty() || !valid_text(reason, 300) {
                return Ok(Err(AuthError::InvalidReason));
            }
            tx.execute(
                "UPDATE orders SET status='cancelled',cancel_reason=?1,cancelled_by=?2,
                cancelled_at=strftime('%Y-%m-%dT%H:%M:%fZ','now'),revision=revision+1 WHERE id=?3",
                params![reason, actor, id],
            )?;
            audit_entity(tx, actor, "order.cancelled", &id)?;
            Ok(Ok(PosResponse::Order(None)))
        }
        PosAction::Checkout {
            id,
            revision,
            method,
            received_minor,
        } => checkout(
            tx,
            actor,
            &id,
            revision,
            Tender::Retail(method, received_minor),
        ),
        PosAction::MonthlyCheckout {
            id,
            revision,
            user_id,
        } => {
            if !shop::monthly::can_checkout(tx, actor)? {
                return Ok(Err(AuthError::Forbidden));
            }
            checkout(tx, actor, &id, revision, Tender::Monthly(&user_id))
        }
        PosAction::MonthlyQuote { id, revision } => {
            if !shop::monthly::can_checkout(tx, actor)? {
                return Ok(Err(AuthError::Forbidden));
            }
            if let Err(error) = open_order(tx, &id, revision)? {
                return Ok(Err(error));
            }
            Ok(monthly_total(tx, &id)?
                .map(PosResponse::MonthlyQuote)
                .ok_or(AuthError::MissingCost))
        }
        PosAction::Invoice { number } => {
            if tx.query_row("SELECT EXISTS(SELECT 1 FROM invoices WHERE number=?1 AND monthly_user_id IS NOT NULL
                AND monthly_user_id<>?2)",params![number,actor],|r|r.get::<_,bool>(0))? && !shop::monthly::owner(tx,actor)? {
                return Ok(Err(AuthError::Forbidden));
            }
            Ok(invoice(tx, number)?.and_then(|invoice| {
                if invoice.summary.status == "deleted" {
                    Err(AuthError::OrderMissing)
                } else {
                    Ok(PosResponse::Invoice(invoice))
                }
            }))
        }
        PosAction::Invoices {
            number,
            date,
            method,
            before,
        } => {
            if date.as_ref().is_some_and(|value| value.len() != 10)
                || number.is_some_and(|n| n <= 0)
                || before.is_some_and(|n| n <= 0)
            {
                return Ok(Err(AuthError::InvalidFilter));
            }
            if let Some(date) = &date {
                if !tx.query_row("SELECT date(?1) IS ?1", [date], |r| r.get::<_, bool>(0))? {
                    return Ok(Err(AuthError::InvalidFilter));
                }
            }
            let mut query=tx.prepare(&format!("{INVOICE_SELECT} WHERE i.number IS NOT NULL AND i.monthly_user_id IS NULL AND i.status<>'deleted'
                AND (?1 IS NULL OR i.number=?1) AND (?2 IS NULL OR i.business_date=?2)
                AND (?3 IS NULL OR p.method=?3) AND (?4 IS NULL OR i.number<?4) ORDER BY i.number DESC LIMIT ?5"))?;
            let records = query
                .query_map(
                    params![number, date, method.map(Method::code), before, INVOICE_PAGE],
                    summary,
                )?
                .collect::<rusqlite::Result<_>>()?;
            Ok(Ok(PosResponse::History(records)))
        }
    }
}

impl Auth {
    pub fn pos_action(&self, action: PosAction) -> Result<PosResponse, AuthError> {
        let required: &[&str] = match action {
            PosAction::Invoices { .. } | PosAction::Invoice { .. } => &["invoices.read"],
            PosAction::Discount { .. } => &["pos.sell", "pos.discount"],
            PosAction::Cancel { .. } => &["pos.sell", "pos.cancel"],
            _ => &["pos.sell"],
        };
        self.authorized(required, |tx, actor| {
            tx.execute_batch("SAVEPOINT pos_action")?;
            let result = execute(tx, actor, action)?;
            if result.is_err() {
                tx.execute_batch("ROLLBACK TO pos_action")?;
            }
            tx.execute_batch("RELEASE pos_action")?;
            Ok(result)
        })
    }
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct InvoiceEvent {
    action: String,
    actor_name: String,
    reason: String,
    restored_stock: bool,
    financial_reversal_minor: i64,
    recorded_at: String,
}

#[derive(Debug, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum InvoiceAdminAction {
    Preview {
        number: i64,
    },
    DeletedHistory {
        before: Option<i64>,
    },
    DeletedInvoice {
        number: i64,
    },
    ReverseDirect {
        number: i64,
        delete: bool,
        reason: String,
    },
    Reverse {
        number: i64,
        delete: bool,
        reason: String,
        restore_stock: bool,
    },
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReturnItem {
    name: String,
    quantity: i64,
    measure: String,
    direct: bool,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReversePreview {
    financial_reversal_minor: i64,
    items: Vec<ReturnItem>,
}
#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum InvoiceAdminResponse {
    Preview(ReversePreview),
    History(Vec<InvoiceSummary>),
    ExtraOptions(Vec<Extra>),
    Shortage(Option<String>),
    MonthlyQuote(i64),
    Invoice(Box<Invoice>),
}

fn owner_identity(tx: &Transaction<'_>, actor: &str) -> crate::Result<Option<(String, String)>> {
    Ok(tx.query_row("SELECT display_name,password_hash FROM users WHERE id=?1 AND active=1 AND EXISTS(
         SELECT 1 FROM user_roles ur JOIN roles r ON r.id=ur.role_id WHERE ur.user_id=?1 AND r.code='owner')",
        [actor],|r|Ok((r.get(0)?,r.get(1)?))).optional()?)
}

fn invoice_identity(
    tx: &Transaction<'_>,
    number: i64,
) -> crate::Result<Option<(String, String, i64)>> {
    Ok(tx
        .query_row(
            "SELECT id,status,total_minor FROM invoices WHERE number=?1",
            [number],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?)
}

impl Auth {
    pub fn invoice_admin(
        &self,
        action: InvoiceAdminAction,
        password: Option<&str>,
    ) -> Result<InvoiceAdminResponse, AuthError> {
        self.authorized(&["invoices.admin"],|tx,actor| {
            let Some((actor_name,hash))=owner_identity(tx,actor)? else {return Ok(Err(AuthError::Forbidden));};
            let direct_only=matches!(action,InvoiceAdminAction::ReverseDirect{..});
            let restore_stock=direct_only || matches!(action,InvoiceAdminAction::Reverse{restore_stock:true,..});
            match action {
                InvoiceAdminAction::Preview { number }=>{
                    let Some((id,status,total))=invoice_identity(tx,number)? else{return Ok(Err(AuthError::OrderMissing));};
                    if status=="deleted" {return Ok(Err(AuthError::OrderClosed));}
                    let items=stock::returnable(tx,&id)?.into_iter().map(|item|{
                        let measure=tx.query_row("SELECT CASE WHEN u.symbol='g' THEN 'gram' WHEN u.symbol='ml' THEN 'ml' ELSE 'unit' END FROM inventory_transactions m JOIN inventory_items s ON s.id=m.inventory_item_id JOIN units u ON u.id=s.unit_id WHERE m.id=?1",
                            [&item.id],|r|r.get(0))?;
                        Ok(ReturnItem{name:item.name,quantity:item.quantity,measure,direct:item.direct})
                    }).collect::<rusqlite::Result<_>>()?;
                    Ok(Ok(InvoiceAdminResponse::Preview(ReversePreview{financial_reversal_minor:if status=="paid"{total}else{0},items})))
                }
                InvoiceAdminAction::DeletedHistory {before}=>{
                    let mut stmt=tx.prepare(&format!("{INVOICE_SELECT} WHERE i.status='deleted' AND (?1 IS NULL OR i.number<?1) ORDER BY i.number DESC LIMIT ?2"))?;
                    let list=stmt.query_map(params![before,INVOICE_PAGE],summary)?.collect::<rusqlite::Result<_>>()?;
                    Ok(Ok(InvoiceAdminResponse::History(list)))
                }
                InvoiceAdminAction::DeletedInvoice {number}=>Ok(invoice(tx,number)?.and_then(|invoice| {
                    if invoice.summary.status!="deleted" {Err(AuthError::OrderMissing)}
                    else {Ok(InvoiceAdminResponse::Invoice(Box::new(invoice)))}
                })),
                InvoiceAdminAction::Reverse {number,delete,reason,..} | InvoiceAdminAction::ReverseDirect {number,delete,reason}=>{
                    let reason=reason.trim();
                    if reason.is_empty() || !valid_text(reason,300){return Ok(Err(AuthError::InvalidReason));}
                    if !password.is_some_and(|password|password.len()<=256 && crate::auth::verify_password(password,&hash)){
                        return Ok(Err(AuthError::InvalidCredentials));
                    }
                    let Some((id,prior,total))=invoice_identity(tx,number)? else{return Ok(Err(AuthError::OrderMissing));};
                    if prior=="deleted" || (!delete && prior=="cancelled") {
                        return Ok(invoice(tx,number)?.map(|invoice| InvoiceAdminResponse::Invoice(Box::new(invoice))));
                    }
                    let (status,action,movement)=if delete {("deleted","delete","delete_reversal")} else {("cancelled","cancel","cancel_reversal")};
                    let restored=restore_stock && stock::return_invoice(tx,&id,actor,movement,reason,direct_only)?;
                    tx.execute("INSERT INTO invoice_admin_events(id,invoice_id,action,actor_id,actor_name,reason,restored_stock,financial_reversal_minor)
                        VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
                        params![Uuid::new_v4().to_string(),id,action,actor,actor_name,reason,restored,if prior=="paid"{total}else{0}])?;
                    tx.execute("UPDATE invoices SET status=?1 WHERE id=?2",params![status,id])?;
                    audit_entity(tx,actor,if delete{"invoice.deleted"}else{"invoice.cancelled"},&id)?;
                    Ok(invoice(tx,number)?.map(|invoice| InvoiceAdminResponse::Invoice(Box::new(invoice))))
                }
            }
        })
    }

    pub fn net_sales(&self) -> Result<i64, AuthError> {
        self.authorized(&["reports.sales.read"],|tx,_| {
            Ok(Ok(tx.query_row("SELECT COALESCE(SUM(total_minor),0) FROM invoices WHERE number IS NOT NULL AND monthly_user_id IS NULL AND status='paid'",[],|r|r.get(0))?))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        auth::UserEdit,
        catalog::{CatalogAction, ImageEdit},
        tables::TableAction,
        Database,
    };
    use base64::{engine::general_purpose::STANDARD, Engine};
    use std::{path::Path, sync::Arc};

    fn owner(dir: &Path) -> (Auth, Arc<Database>, String) {
        let db = Arc::new(Database::new(dir.to_owned()));
        let auth = Auth::new(db.clone());
        let password = Uuid::new_v4().to_string();
        auth.setup("Synthetic owner", "owner", &password, &password)
            .unwrap();
        (auth, db, password)
    }

    fn category(auth: &Auth) -> String {
        auth.catalog_action(CatalogAction::SaveCategory {
            id: None,
            name: "Test drinks".into(),
            active: true,
        })
        .unwrap()
        .categories
        .remove(0)
        .id
    }

    fn image() -> String {
        let bytes = image::DynamicImage::new_rgb8(4, 4);
        let mut output = std::io::Cursor::new(Vec::new());
        bytes
            .write_to(&mut output, image::ImageFormat::Png)
            .unwrap();
        format!(
            "data:image/png;base64,{}",
            STANDARD.encode(output.into_inner())
        )
    }

    fn product(auth: &Auth, category_id: &str, name: &str, price_minor: i64) -> String {
        auth.catalog_action(CatalogAction::SaveProduct {
            id: None,
            name: name.into(),
            translated_name: Some(format!("{name} EN")),
            category_id: category_id.into(),
            price_minor,
            cost_minor: Some(100),
            active: true,
            image: ImageEdit::Replace { data: image() },
            stock: None,
        })
        .unwrap()
        .products
        .into_iter()
        .find(|p| p.name == name)
        .unwrap()
        .id
    }

    fn line(
        auth: &Auth,
        id: &str,
        table: Option<&str>,
        revision: i64,
        product: &str,
        quantity: i64,
    ) -> Result<Order, AuthError> {
        auth.pos_action(PosAction::Line {
            id: id.into(),
            table_id: table.map(str::to_owned),
            revision,
            product_id: product.into(),
            quantity,
        })
        .map(order_response)
    }
    fn order_response(response: PosResponse) -> Order {
        let PosResponse::Order(Some(order)) = response else {
            panic!("order")
        };
        order
    }
    fn paid(response: PosResponse) -> Invoice {
        let PosResponse::Invoice(invoice) = response else {
            panic!("invoice")
        };
        invoice
    }

    #[test]
    fn table_checkout_is_idempotent_and_keeps_historical_snapshots_after_restart() {
        let dir = tempfile::tempdir().unwrap();
        let (auth, db, password) = owner(dir.path());
        let cat = category(&auth);
        let coffee = product(&auth, &cat, "Coffee", 5_000);
        let tea = product(&auth, &cat, "Tea", 3_500);
        let table = auth.table_action(TableAction::Read).unwrap().remove(0);
        let id = Uuid::new_v4().to_string();
        let unknown = Uuid::new_v4().to_string();
        assert!(matches!(
            line(&auth, &unknown, Some(&table.id), 0, &unknown, 1),
            Err(AuthError::ProductUnavailable)
        ));
        assert!(auth.table_action(TableAction::Read).unwrap()[0]
            .order_opened_at
            .is_none());
        let order = line(&auth, &id, Some(&table.id), 0, &coffee, 2).unwrap();
        assert!(matches!(
            line(&auth, &id, Some(&table.id), 0, &coffee, 3),
            Err(AuthError::StaleOrder)
        ));
        assert!(matches!(
            line(&auth, &unknown, Some(&table.id), 0, &coffee, 1),
            Err(AuthError::OccupiedTable)
        ));
        assert_eq!(
            auth.table_action(TableAction::Read).unwrap()[0].order_total_minor,
            Some(10_000)
        );
        assert_eq!(
            auth.table_action(TableAction::SetActive {
                id: table.id.clone(),
                active: false
            })
            .unwrap_err(),
            AuthError::OccupiedTable
        );
        drop(auth);
        drop(db);
        let db = Arc::new(Database::new(dir.path().to_owned()));
        let auth = Auth::new(db.clone());
        auth.login("owner", &password).unwrap();
        let reopened = order_response(
            auth.pos_action(PosAction::View {
                table_id: Some(table.id.clone()),
                order_id: None,
            })
            .unwrap(),
        );
        assert_eq!(reopened.revision, order.revision);
        let order = line(&auth, &id, Some(&table.id), reopened.revision, &tea, 1).unwrap();
        assert_eq!(order.totals.subtotal_minor, 13_500);
        assert!(matches!(
            auth.pos_action(PosAction::Discount {
                id: id.clone(),
                revision: order.revision,
                kind: DiscountKind::Fixed,
                value: 13_501
            }),
            Err(AuthError::InvalidDiscount)
        ));
        let order = order_response(
            auth.pos_action(PosAction::Discount {
                id: id.clone(),
                revision: order.revision,
                kind: DiscountKind::Fixed,
                value: 1_000,
            })
            .unwrap(),
        );
        let checkout = |received| PosAction::Checkout {
            id: id.clone(),
            revision: order.revision,
            method: Method::Cash,
            received_minor: Some(received),
        };
        assert!(matches!(
            auth.pos_action(checkout(12_499)),
            Err(AuthError::InsufficientCash)
        ));
        let invoice = paid(auth.pos_action(checkout(15_000)).unwrap());
        assert_eq!(
            (invoice.summary.total_minor, invoice.change_minor),
            (12_500, Some(2_500))
        );
        assert_eq!(paid(auth.pos_action(checkout(99)).unwrap()), invoice);
        assert!(auth.table_action(TableAction::Read).unwrap()[0]
            .order_opened_at
            .is_none());
        auth.catalog_action(CatalogAction::SaveProduct {
            id: Some(coffee),
            name: "Renamed".into(),
            translated_name: None,
            category_id: cat,
            price_minor: 6_000,
            cost_minor: None,
            active: false,
            image: ImageEdit::Keep,
            stock: None,
        })
        .unwrap();
        auth.table_action(TableAction::Save {
            id: Some(table.id),
            number: 10,
            name: "Renamed table".into(),
        })
        .unwrap();
        assert_eq!(
            paid(
                auth.pos_action(PosAction::Invoice {
                    number: invoice.summary.number
                })
                .unwrap()
            ),
            invoice
        );
        db.transaction(|tx| {
            for query in [
                "SELECT COUNT(*) FROM payments WHERE pos=1",
                "SELECT COUNT(*) FROM invoices WHERE number IS NOT NULL",
                "SELECT COUNT(*) FROM orders WHERE status='completed'",
            ] {
                assert_eq!(tx.query_row(query, [], |r| r.get::<_, i64>(0))?, 1);
            }
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn takeaway_rounding_access_failures_and_backup_recovery() {
        let dir = tempfile::tempdir().unwrap();
        let (auth, db, password) = owner(dir.path());
        let cat = category(&auth);
        let product = product(&auth, &cat, "Fixture", 101);
        let id = Uuid::new_v4().to_string();
        for role in ["cashier", "inventory_clerk"] {
            auth.save_user(UserEdit {
                id: None,
                username: role,
                display_name: role,
                roles: &[role.into()],
                active: true,
                password: Some(&password),
            })
            .unwrap();
        }
        let member = Auth::new(db.clone());
        assert!(matches!(
            member.pos_action(PosAction::OpenOrders),
            Err(AuthError::Locked)
        ));
        member.login("inventory_clerk", &password).unwrap();
        assert!(matches!(
            member.pos_action(PosAction::OpenOrders),
            Err(AuthError::Forbidden)
        ));
        assert!(matches!(
            member.pos_action(PosAction::Invoices {
                number: None,
                date: None,
                method: None,
                before: None
            }),
            Err(AuthError::Forbidden)
        ));
        member.logout().unwrap();
        member.login("cashier", &password).unwrap();
        assert!(member
            .catalog_action(CatalogAction::Read)
            .unwrap()
            .products
            .iter()
            .all(|p| p.cost_minor.is_none()));
        assert!(matches!(
            member.catalog_action(CatalogAction::Manage),
            Err(AuthError::Forbidden)
        ));
        let order = line(&member, &id, None, 0, &product, 1).unwrap();
        assert!(matches!(
            member.pos_action(PosAction::Discount {
                id: id.clone(),
                revision: order.revision,
                kind: DiscountKind::Percent,
                value: 5_000
            }),
            Err(AuthError::Forbidden)
        ));
        assert!(matches!(
            member.pos_action(PosAction::Cancel {
                id: id.clone(),
                revision: order.revision,
                reason: "Test".into()
            }),
            Err(AuthError::Forbidden)
        ));
        let order = order_response(
            auth.pos_action(PosAction::Discount {
                id: id.clone(),
                revision: order.revision,
                kind: DiscountKind::Percent,
                value: 5_000,
            })
            .unwrap(),
        );
        assert_eq!(order.totals.discount_minor, 51);
        assert!(line_amount(9999, MAX_MINOR, "unit").is_err());
        db.transaction(|tx| {
            tx.execute_batch("CREATE TRIGGER reject_payment BEFORE INSERT ON payments BEGIN SELECT RAISE(ABORT,'fixture'); END;")?;
            Ok(())
        }).unwrap();
        let checkout = || PosAction::Checkout {
            id: id.clone(),
            revision: order.revision,
            method: Method::Card,
            received_minor: None,
        };
        assert!(matches!(
            member.pos_action(checkout()),
            Err(AuthError::DatabaseUnavailable)
        ));
        db.transaction(|tx| {
            assert_eq!(
                tx.query_row("SELECT COUNT(*) FROM invoices", [], |r| r.get::<_, i64>(0))?,
                0
            );
            assert_eq!(
                tx.query_row("SELECT COUNT(*) FROM payments", [], |r| r.get::<_, i64>(0))?,
                0
            );
            tx.execute_batch("DROP TRIGGER reject_payment")?;
            Ok(())
        })
        .unwrap();
        let invoice = paid(member.pos_action(checkout()).unwrap());
        assert_eq!(invoice.summary.total_minor, 50);
        assert!(auth
            .table_action(TableAction::Read)
            .unwrap()
            .iter()
            .all(|table| table.order_opened_at.is_none()));
        let table = auth.table_action(TableAction::Read).unwrap().remove(0);
        let next_id = Uuid::new_v4().to_string();
        let next = line(&auth, &next_id, Some(&table.id), 0, &product, 2).unwrap();
        let mut bytes = Vec::new();
        db.write_backup(&mut bytes).unwrap();
        let dest = tempfile::tempdir().unwrap();
        let target = Arc::new(Database::new(dest.path().to_owned()));
        target
            .restore_prepared(target.prepare_backup(&mut bytes.as_slice()).unwrap())
            .unwrap();
        let target = Auth::new(target);
        target.login("owner", &password).unwrap();
        assert_eq!(
            target.catalog_action(CatalogAction::Read).unwrap().products[0].image,
            Some(image())
        );
        assert_eq!(
            target.table_action(TableAction::Read).unwrap()[0].order_total_minor,
            Some(202)
        );
        assert_eq!(
            paid(
                target
                    .pos_action(PosAction::Invoice {
                        number: invoice.summary.number
                    })
                    .unwrap()
            ),
            invoice
        );
        let next = paid(
            target
                .pos_action(PosAction::Checkout {
                    id: next_id,
                    revision: next.revision,
                    method: Method::Electronic,
                    received_minor: None,
                })
                .unwrap(),
        );
        assert_eq!(next.summary.number, invoice.summary.number + 1);
    }
    #[test]
    fn cancellation_keeps_history_and_free_checkout_records_settlement() {
        let dir = tempfile::tempdir().unwrap();
        let (auth, db, _) = owner(dir.path());
        let category = category(&auth);
        let product = product(&auth, &category, "Sample", 100);
        assert!(matches!(
            auth.catalog_action(CatalogAction::SaveProduct {
                id: None,
                name: "Invalid image".into(),
                translated_name: None,
                category_id: category.clone(),
                price_minor: 100,
                cost_minor: None,
                active: true,
                image: ImageEdit::Replace {
                    data: "data:image/png;base64,AAAA".into()
                },
                stock: None,
            }),
            Err(AuthError::InvalidImage)
        ));
        let table = auth.table_action(TableAction::Read).unwrap().remove(0);
        let id = Uuid::new_v4().to_string();
        let record = line(&auth, &id, Some(&table.id), 0, &product, 1).unwrap();
        let cancellation = |reason: &str| PosAction::Cancel {
            id: id.clone(),
            revision: record.revision,
            reason: reason.into(),
        };
        assert!(matches!(
            auth.pos_action(cancellation(" ")),
            Err(AuthError::InvalidReason)
        ));
        auth.pos_action(cancellation("Synthetic cancellation"))
            .unwrap();
        assert!(auth.table_action(TableAction::Read).unwrap()[0]
            .order_opened_at
            .is_none());
        assert!(matches!(
            line(&auth, &id, Some(&table.id), record.revision, &product, 2),
            Err(AuthError::OrderClosed)
        ));
        assert!(matches!(
            auth.catalog_action(CatalogAction::DeleteProduct {
                id: product.clone()
            }),
            Err(AuthError::Forbidden)
        ));
        assert!(matches!(
            auth.catalog_action(CatalogAction::DeleteCategory { id: category }),
            Err(AuthError::CatalogInUse)
        ));
        db.transaction(|tx| {
            assert_eq!(
                tx.query_row("SELECT cancel_reason FROM orders WHERE id=?1", [&id], |r| r
                    .get::<_, String>(0))?,
                "Synthetic cancellation"
            );
            Ok(())
        })
        .unwrap();
        let free_id = Uuid::new_v4().to_string();
        let free = line(&auth, &free_id, None, 0, &product, 1).unwrap();
        let free = order_response(
            auth.pos_action(PosAction::Discount {
                id: free_id.clone(),
                revision: free.revision,
                kind: DiscountKind::Percent,
                value: 10000,
            })
            .unwrap(),
        );
        let invoice = paid(
            auth.pos_action(PosAction::Checkout {
                id: free_id,
                revision: free.revision,
                method: Method::Cash,
                received_minor: Some(0),
            })
            .unwrap(),
        );
        assert_eq!(invoice.summary.total_minor, 0);
        assert_eq!(invoice.change_minor, Some(0));
        db.transaction(|tx| {
            assert_eq!(
                tx.query_row("SELECT amount_minor FROM payments WHERE pos=1", [], |r| r
                    .get::<_, i64>(
                    0
                ))?,
                0
            );
            Ok(())
        })
        .unwrap();
    }
}
