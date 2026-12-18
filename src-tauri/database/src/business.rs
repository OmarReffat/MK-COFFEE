//! Local inventory and cash-sale accounting. All quantities are integer millionths
//! of the base unit; monetary values are integer minor units. No runtime JS valuation.
use crate::{
    auth::{audit_entity, Auth, AuthError},
    DatabaseError,
};
use rusqlite::{params, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;

const MICRO: i64 = 1_000_000;
const MAX: i64 = 9_000_000_000_000;
type Domain<T> = crate::Result<Result<T, AuthError>>;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IngredientInput {
    pub pack_id: String,
    pub quantity_micros: i64,
}
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SaleLine {
    pub variant_id: String,
    pub quantity_micros: i64,
}
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AddonSale {
    material_id: String,
    portions: i64,
    expected_price_minor: i64,
    expected_portion_micros: i64,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Addon {
    material_id: String,
    name: String,
    base_unit: String,
    portion_micros: i64,
    price_minor: i64,
    auto_deduct: bool,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WasteRecord {
    id: String,
    name: String,
    unit: String,
    quantity_micros: i64,
    reason: String,
    actor_name: String,
    cost_minor: i64,
    time: String,
}
#[derive(Debug, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum BusinessAction {
    Inventory,
    AddMaterial {
        name: String,
        base_unit: String,
        discrete: bool,
    },
    ConfigureAddon {
        material_id: String,
        enabled: bool,
        portion_micros: i64,
        price_minor: i64,
        auto_deduct: bool,
    },
    Addons,
    Waste {
        pack_id: String,
        quantity_micros: i64,
        reason: String,
        date: String,
    },
    WasteRecords {
        date: String,
    },
    AddPack {
        parent_id: String,
        name: String,
        count: i64,
    },
    Opening {
        pack_id: String,
        quantity_micros: i64,
        total_minor: i64,
    },
    Issue {
        pack_id: String,
        quantity_micros: i64,
    },
    Purchases {
        date: String,
    },
    Purchase {
        pack_id: String,
        quantity_micros: i64,
        total_minor: i64,
        supplier: String,
        date: String,
    },
    Catalog,
    ProductDetails,
    SaveProduct {
        variant_id: Option<String>,
        name: String,
        unit: String,
        price_minor: i64,
        manual_cost_minor: i64,
        extra_cost_minor: i64,
        auto_deduct: bool,
        ingredients: Vec<IngredientInput>,
    },
    Checkout {
        lines: Vec<SaleLine>,
        #[serde(default)]
        addons: Vec<AddonSale>,
        expected_total_minor: i64,
        date: String,
    },
    Expenses {
        date: String,
    },
    AddExpense {
        name: String,
        amount_minor: i64,
        date: String,
    },
    SalesReport {
        date: String,
    },
    ProfitReport {
        date: String,
    },
    Refund {
        invoice_id: String,
        date: String,
    },
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pack {
    id: String,
    name: String,
    parent_id: Option<String>,
    parent_count: i64,
    base_factor: i64,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Material {
    id: String,
    name: String,
    discrete: bool,
    stock_micros: i64,
    value_minor: i64,
    packs: Vec<Pack>,
    addon: Option<Addon>,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Product {
    variant_id: String,
    name: String,
    unit: String,
    price_minor: i64,
    auto_deduct: bool,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Ingredient {
    pack_id: String,
    quantity_micros: i64,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProductDetail {
    #[serde(flatten)]
    product: Product,
    manual_cost_minor: i64,
    extra_cost_minor: i64,
    ingredients: Vec<Ingredient>,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PurchaseRecord {
    id: String,
    name: String,
    supplier: String,
    quantity_micros: i64,
    pack_name: String,
    pack_quantity_micros: i64,
    total_minor: i64,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExpenseRecord {
    id: String,
    name: String,
    amount_minor: i64,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Invoice {
    id: String,
    time: String,
    total_minor: i64,
    reversal_of: Option<String>,
    reversed: bool,
    items: Vec<InvoiceLine>,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InvoiceLine {
    name: String,
    unit: Option<String>,
    quantity_micros: i64,
    total_minor: i64,
    is_addon: bool,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SalesReport {
    sales_minor: i64,
    invoices: Vec<Invoice>,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfitReport {
    sales_minor: i64,
    cogs_minor: i64,
    expenses_minor: i64,
    waste_minor: i64,
    addon_sales_minor: i64,
    addon_cost_minor: i64,
    purchases_minor: i64,
    gross_minor: i64,
    net_minor: i64,
    cash_flow_minor: i64,
    estimated_lines: i64,
    unknown_cost_lines: i64,
}

#[derive(Debug, Serialize)]
#[serde(tag = "kind", content = "data", rename_all = "snake_case")]
pub enum Reply {
    Done,
    Saved(String),
    Inventory(Vec<Material>),
    Addons(Vec<Addon>),
    WasteRecords(Vec<WasteRecord>),
    Purchases(Vec<PurchaseRecord>),
    Catalog(Vec<Product>),
    ProductDetails(Vec<ProductDetail>),
    Invoice(Invoice),
    Expenses(Vec<ExpenseRecord>),
    SalesReport(SalesReport),
    ProfitReport(ProfitReport),
}

fn id() -> String {
    Uuid::new_v4().to_string()
}
fn text_ok(s: &str) -> bool {
    !s.trim().is_empty() && s.trim().chars().count() <= 80 && !s.chars().any(char::is_control)
}
fn amount_ok(n: i64) -> bool {
    (0..=MAX).contains(&n)
}
fn qty_ok(n: i64) -> bool {
    (1..=MAX).contains(&n)
}
fn date_ok(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 10
        || b[4] != b'-'
        || b[7] != b'-'
        || b.iter()
            .enumerate()
            .any(|(i, c)| i != 4 && i != 7 && !c.is_ascii_digit())
    {
        return false;
    }
    let year: u32 = s[..4].parse().unwrap_or(0);
    let month: usize = s[5..7].parse().unwrap_or(0);
    let day: u32 = s[8..].parse().unwrap_or(0);
    let leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    let days = [
        31,
        if leap { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    (1900..=9999).contains(&year) && (1..=12).contains(&month) && day >= 1 && day <= days[month - 1]
}
fn rounded(num: i128, den: i64) -> Option<i64> {
    if num < 0 || den <= 0 {
        return None;
    }
    let n = (num + i128::from(den) / 2) / i128::from(den);
    i64::try_from(n).ok().filter(|n| amount_ok(*n))
}
fn unit(tx: &Transaction<'_>, label: &str) -> crate::Result<String> {
    if let Some(id) = tx
        .query_row("SELECT id FROM units WHERE symbol=?1", [label], |r| {
            r.get(0)
        })
        .optional()?
    {
        return Ok(id);
    }
    let id = id();
    tx.execute(
        "INSERT INTO units(id,symbol,name) VALUES(?1,?2,?2)",
        params![id, label],
    )?;
    Ok(id)
}
fn balance(tx: &Transaction<'_>, material: &str) -> crate::Result<(i64, i64)> {
    Ok(tx.query_row("SELECT COALESCE(SUM(quantity_delta_microunits),0), COALESCE(SUM(value_delta_minor),0) FROM inventory_transactions WHERE inventory_item_id=?1", [material], |r|Ok((r.get(0)?,r.get(1)?)))?)
}
struct PackInfo {
    material: String,
    name: String,
    factor: i64,
    discrete: bool,
}
fn lookup_pack(tx: &Transaction<'_>, pack: &str) -> crate::Result<Option<PackInfo>> {
    Ok(tx.query_row("SELECT s.inventory_item_id,s.name,s.base_factor,i.discrete FROM stock_units s JOIN inventory_items i ON i.id=s.inventory_item_id WHERE s.id=?1", [pack], |r|Ok(PackInfo {material:r.get(0)?,name:r.get(1)?,factor:r.get(2)?,discrete:r.get(3)?})).optional()?)
}
fn convert(pack: &PackInfo, qty: i64) -> Option<i64> {
    if !qty_ok(qty) {
        return None;
    }
    qty.checked_mul(pack.factor)
        .filter(|n| qty_ok(*n) && (!pack.discrete || n % MICRO == 0))
}
fn move_stock(
    tx: &Transaction<'_>,
    material: &str,
    qty: i64,
    cost: i64,
    reason: &str,
    purchase: Option<&str>,
    invoice: Option<&str>,
) -> crate::Result<String> {
    let movement = id();
    tx.execute("INSERT INTO inventory_transactions(id,inventory_item_id,purchase_item_id,invoice_item_id,quantity_delta_microunits,reason,recorded_at,value_delta_minor) VALUES(?1,?2,?3,?4,?5,?6,strftime('%Y-%m-%dT%H:%M:%fZ','now'),?7)",params![movement,material,purchase,invoice,qty,reason,cost])?;
    Ok(movement)
}
fn addon(tx: &Transaction<'_>, material: &str) -> crate::Result<Option<Addon>> {
    Ok(tx.query_row("SELECT i.id,i.name,u.name,i.addon_portion_micros,i.addon_price_minor,i.addon_auto_deduct FROM inventory_items i JOIN units u ON u.id=i.unit_id WHERE i.id=?1 AND i.is_addon=1", [material], |r| Ok(Addon { material_id:r.get(0)?, name:r.get(1)?, base_unit:r.get(2)?, portion_micros:r.get(3)?, price_minor:r.get(4)?, auto_deduct:r.get(5)? })).optional()?)
}
fn addons(tx: &Transaction<'_>) -> crate::Result<Vec<Addon>> {
    let mut q = tx.prepare("SELECT id FROM inventory_items WHERE is_addon=1 ORDER BY name,id")?;
    let ids = q
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut result = Vec::new();
    for material in ids {
        if let Some(a) = addon(tx, &material)? {
            result.push(a);
        }
    }
    Ok(result)
}
fn waste_records(tx: &Transaction<'_>, date: &str) -> crate::Result<Vec<WasteRecord>> {
    let mut q=tx.prepare("SELECT id,material_name,pack_name,pack_quantity_micros,reason,actor_name,cost_minor,recorded_at FROM stock_waste WHERE business_date=?1 ORDER BY recorded_at DESC,id")?;
    let rows = q
        .query_map([date], |r| {
            Ok(WasteRecord {
                id: r.get(0)?,
                name: r.get(1)?,
                unit: r.get(2)?,
                quantity_micros: r.get(3)?,
                reason: r.get(4)?,
                actor_name: r.get(5)?,
                cost_minor: r.get(6)?,
                time: r.get(7)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}
fn materials(tx: &Transaction<'_>) -> crate::Result<Vec<Material>> {
    let mut q = tx.prepare("SELECT id,name,discrete FROM inventory_items ORDER BY name,id")?;
    let rows = q
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, bool>(2)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut out = Vec::new();
    for (id, name, discrete) in rows {
        let (stock_micros, value_minor) = balance(tx, &id)?;
        let mut q = tx.prepare("SELECT id,name,parent_id,parent_count,base_factor FROM stock_units WHERE inventory_item_id=?1 ORDER BY base_factor,id")?;
        let packs = q
            .query_map([&id], |r| {
                Ok(Pack {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    parent_id: r.get(2)?,
                    parent_count: r.get(3)?,
                    base_factor: r.get(4)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        out.push(Material {
            addon: addon(tx, &id)?,
            id,
            name,
            discrete,
            stock_micros,
            value_minor,
            packs,
        });
    }
    Ok(out)
}
fn catalog(tx: &Transaction<'_>) -> crate::Result<Vec<ProductDetail>> {
    let mut q = tx.prepare("SELECT v.id,p.name,u.name,v.price_minor,v.auto_deduct,v.manual_cost_minor,v.extra_cost_minor FROM product_variants v JOIN products p ON p.id=v.product_id JOIN units u ON u.id=v.unit_id ORDER BY p.name,v.name,v.id")?;
    let rows = q
        .query_map([], |r| {
            Ok((
                Product {
                    variant_id: r.get(0)?,
                    name: r.get(1)?,
                    unit: r.get(2)?,
                    price_minor: r.get(3)?,
                    auto_deduct: r.get(4)?,
                },
                r.get::<_, i64>(5)?,
                r.get::<_, i64>(6)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    rows.into_iter()
        .map(|(product, manual_cost_minor, extra_cost_minor)| {
            let ingredients = latest_recipe(tx, &product.variant_id)?
                .into_iter()
                .map(|(pack_id, quantity_micros, _)| Ingredient {
                    pack_id,
                    quantity_micros,
                })
                .collect();
            Ok(ProductDetail {
                product,
                manual_cost_minor,
                extra_cost_minor,
                ingredients,
            })
        })
        .collect()
}
// Base pack IDs equal material IDs in the migration and in AddMaterial.
fn latest_recipe(tx: &Transaction<'_>, variant: &str) -> crate::Result<Vec<(String, i64, bool)>> {
    let mut q = tx.prepare("SELECT i.inventory_item_id,i.quantity_microunits,m.discrete FROM recipe_ingredients i JOIN inventory_items m ON m.id=i.inventory_item_id WHERE i.recipe_id=(SELECT id FROM recipes WHERE variant_id=?1 ORDER BY version DESC LIMIT 1) ORDER BY i.inventory_item_id")?;
    let result = q
        .query_map([variant], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(result)
}
fn purchases(tx: &Transaction<'_>, date: &str) -> crate::Result<Vec<PurchaseRecord>> {
    let mut q=tx.prepare("SELECT p.id,i.name,s.name,l.quantity_microunits,COALESCE(l.pack_name,u.name),COALESCE(l.pack_quantity_microunits,l.quantity_microunits),l.total_minor FROM purchases p JOIN purchase_items l ON l.purchase_id=p.id JOIN inventory_items i ON i.id=l.inventory_item_id JOIN units u ON u.id=i.unit_id JOIN suppliers s ON s.id=p.supplier_id WHERE p.business_date=?1 ORDER BY p.recorded_at DESC,p.id")?;
    let rows = q
        .query_map([date], |r| {
            Ok(PurchaseRecord {
                id: r.get(0)?,
                name: r.get(1)?,
                supplier: r.get(2)?,
                quantity_micros: r.get(3)?,
                pack_name: r.get(4)?,
                pack_quantity_micros: r.get(5)?,
                total_minor: r.get(6)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}
fn expenses(tx: &Transaction<'_>, date: &str) -> crate::Result<Vec<ExpenseRecord>> {
    let mut q=tx.prepare("SELECT id,name,amount_minor FROM expenses WHERE business_date=?1 ORDER BY recorded_at DESC,id")?;
    let rows = q
        .query_map([date], |r| {
            Ok(ExpenseRecord {
                id: r.get(0)?,
                name: r.get(1)?,
                amount_minor: r.get(2)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}
fn invoice(tx: &Transaction<'_>, invoice_id: &str) -> crate::Result<Invoice> {
    let mut inv=tx.query_row("SELECT i.id,i.issued_at,i.total_minor,i.reversal_of,EXISTS(SELECT 1 FROM invoices r WHERE r.reversal_of=i.id) FROM invoices i WHERE i.id=?1",[invoice_id],|r|Ok(Invoice{id:r.get(0)?,time:r.get(1)?,total_minor:r.get(2)?,reversal_of:r.get(3)?,reversed:r.get(4)?,items:vec![]}))?;
    let mut q=tx.prepare("SELECT name_snapshot,unit_snapshot,quantity_microunits,total_minor,addon_inventory_item_id IS NOT NULL FROM invoice_items WHERE invoice_id=?1 ORDER BY rowid")?;
    inv.items = q
        .query_map([invoice_id], |r| {
            Ok(InvoiceLine {
                name: r.get(0)?,
                unit: r.get(1)?,
                quantity_micros: r.get(2)?,
                total_minor: r.get(3)?,
                is_addon: r.get(4)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(inv)
}
fn sales_report(tx: &Transaction<'_>, date: &str) -> crate::Result<SalesReport> {
    let mut q = tx.prepare(
        "SELECT id FROM invoices WHERE business_date=?1 ORDER BY issued_at DESC,rowid DESC",
    )?;
    let ids = q
        .query_map([date], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let invoices = ids
        .iter()
        .map(|i| invoice(tx, i))
        .collect::<crate::Result<Vec<_>>>()?;
    let sales_minor = tx.query_row(
        "SELECT COALESCE(SUM(total_minor),0) FROM invoices WHERE business_date=?1",
        [date],
        |r| r.get(0),
    )?;
    Ok(SalesReport {
        sales_minor,
        invoices,
    })
}
fn profit_report(tx: &Transaction<'_>, date: &str) -> crate::Result<ProfitReport> {
    let sales_minor: i64 = tx.query_row(
        "SELECT COALESCE(SUM(total_minor),0) FROM invoices WHERE business_date=?1",
        [date],
        |r| r.get(0),
    )?;
    let (cogs_minor, estimated_lines, unknown_cost_lines):(i64,i64,i64)=tx.query_row("SELECT COALESCE(SUM(l.historical_cost_minor),0),COALESCE(SUM(CASE WHEN l.cost_estimated=1 THEN 1 ELSE 0 END),0),COALESCE(SUM(CASE WHEN l.historical_cost_minor IS NULL THEN 1 ELSE 0 END),0) FROM invoice_items l JOIN invoices i ON i.id=l.invoice_id WHERE i.business_date=?1",[date],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?)))?;
    let expenses_minor: i64 = tx.query_row(
        "SELECT COALESCE(SUM(amount_minor),0) FROM expenses WHERE business_date=?1",
        [date],
        |r| r.get(0),
    )?;
    let purchases_minor:i64=tx.query_row("SELECT COALESCE(SUM(l.total_minor),0) FROM purchase_items l JOIN purchases p ON p.id=l.purchase_id WHERE p.business_date=?1",[date],|r|r.get(0))?;
    let waste_minor: i64 = tx.query_row(
        "SELECT COALESCE(SUM(cost_minor),0) FROM stock_waste WHERE business_date=?1",
        [date],
        |r| r.get(0),
    )?;
    let (addon_sales_minor,addon_cost_minor):(i64,i64)=tx.query_row("SELECT COALESCE(SUM(l.total_minor),0),COALESCE(SUM(l.historical_cost_minor),0) FROM invoice_items l JOIN invoices i ON i.id=l.invoice_id WHERE i.business_date=?1 AND l.addon_inventory_item_id IS NOT NULL",[date],|r|Ok((r.get(0)?,r.get(1)?)))?;
    let gross_minor = sales_minor
        .checked_sub(cogs_minor)
        .ok_or(DatabaseError::OperationFailed)?;
    let net_minor = gross_minor
        .checked_sub(expenses_minor)
        .and_then(|n| n.checked_sub(waste_minor))
        .ok_or(DatabaseError::OperationFailed)?;
    let cash_sales_minor: i64 = tx.query_row("SELECT COALESCE(SUM(p.amount_minor),0) FROM payments p JOIN invoices i ON i.id=p.invoice_id WHERE i.business_date=?1 AND p.method='cash'",[date],|r|r.get(0))?;
    let cash_flow_minor = cash_sales_minor
        .checked_sub(expenses_minor)
        .and_then(|n| n.checked_sub(purchases_minor))
        .ok_or(DatabaseError::OperationFailed)?;
    Ok(ProfitReport {
        sales_minor,
        cogs_minor,
        expenses_minor,
        waste_minor,
        addon_sales_minor,
        addon_cost_minor,
        purchases_minor,
        gross_minor,
        net_minor,
        cash_flow_minor,
        estimated_lines,
        unknown_cost_lines,
    })
}

struct PlannedLine {
    variant: String,
    name: String,
    unit: String,
    qty: i64,
    price: i64,
    total: i64,
    cost: i64,
    estimated: bool,
    usage: Vec<(String, i64, i64)>,
}
struct PlannedAddon {
    material: String,
    name: String,
    portions: i64,
    portion_micros: i64,
    price: i64,
    total: i64,
    cost: Option<i64>,
    auto: bool,
    qty: i64,
}
fn checkout(
    tx: &Transaction<'_>,
    actor: &str,
    lines: Vec<SaleLine>,
    addon_lines: Vec<AddonSale>,
    expected: i64,
    date: &str,
) -> Domain<Reply> {
    if !date_ok(date)
        || !qty_ok(expected)
        || lines.is_empty()
        || lines.len() + addon_lines.len() > 200
    {
        return Ok(Err(AuthError::InvalidBusinessInput));
    }
    let mut left = BTreeMap::<String, (i64, i64)>::new();
    let mut plan = Vec::new();
    let mut seen = BTreeSet::new();
    let mut total = 0i64;
    for l in lines {
        if !qty_ok(l.quantity_micros) || !seen.insert(l.variant_id.clone()) {
            return Ok(Err(AuthError::InvalidBusinessInput));
        }
        let Some((name,unit,price,auto,manual))=tx.query_row("SELECT p.name,u.name,v.price_minor,v.auto_deduct,CASE WHEN v.auto_deduct=1 THEN v.extra_cost_minor ELSE v.manual_cost_minor END FROM product_variants v JOIN products p ON p.id=v.product_id JOIN units u ON u.id=v.unit_id WHERE v.id=?1",[&l.variant_id],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,i64>(2)?,r.get::<_,bool>(3)?,r.get::<_,i64>(4)?))).optional()? else{return Ok(Err(AuthError::BusinessRecordMissing));};
        let Some(line_total) = rounded(i128::from(price) * i128::from(l.quantity_micros), MICRO)
        else {
            return Ok(Err(AuthError::InvalidBusinessInput));
        };
        let Some(mut cost) = rounded(i128::from(manual) * i128::from(l.quantity_micros), MICRO)
        else {
            return Ok(Err(AuthError::InvalidBusinessInput));
        };
        let Some(n) = total.checked_add(line_total).filter(|n| amount_ok(*n)) else {
            return Ok(Err(AuthError::InvalidBusinessInput));
        };
        total = n;
        let mut usage = Vec::new();
        if auto {
            let recipe = latest_recipe(tx, &l.variant_id)?;
            if recipe.is_empty() {
                return Ok(Err(AuthError::InvalidBusinessInput));
            }
            for (material, needed, discrete) in recipe {
                let exact = i128::from(needed) * i128::from(l.quantity_micros);
                if exact % i128::from(MICRO) != 0 {
                    return Ok(Err(AuthError::InvalidBusinessInput));
                }
                let Some(qty) = i64::try_from(exact / i128::from(MICRO))
                    .ok()
                    .filter(|n| qty_ok(*n) && (!discrete || n % MICRO == 0))
                else {
                    return Ok(Err(AuthError::InvalidBusinessInput));
                };
                if !left.contains_key(&material) {
                    left.insert(material.clone(), balance(tx, &material)?);
                }
                let (stock, value) = left
                    .get_mut(&material)
                    .ok_or(DatabaseError::OperationFailed)?;
                if *stock < qty || *value < 0 {
                    return Ok(Err(AuthError::InsufficientStock));
                }
                let Some(used_cost) = rounded(i128::from(*value) * i128::from(qty), *stock) else {
                    return Ok(Err(AuthError::InvalidBusinessInput));
                };
                *stock -= qty;
                *value -= used_cost;
                let Some(c) = cost.checked_add(used_cost).filter(|n| amount_ok(*n)) else {
                    return Ok(Err(AuthError::InvalidBusinessInput));
                };
                cost = c;
                usage.push((material, qty, used_cost));
            }
        }
        plan.push(PlannedLine {
            variant: l.variant_id,
            name,
            unit,
            qty: l.quantity_micros,
            price,
            total: line_total,
            cost,
            estimated: !auto || manual > 0,
            usage,
        });
    }
    // Optional order-level add-ons share the same reservation map as drink recipes.
    let mut addon_plan = Vec::new();
    let mut addon_seen = BTreeSet::new();
    for l in addon_lines {
        if !l.portions.checked_mul(MICRO).is_some_and(qty_ok)
            || !addon_seen.insert(l.material_id.clone())
        {
            return Ok(Err(AuthError::InvalidBusinessInput));
        }
        let Some(a) = addon(tx, &l.material_id)? else {
            return Ok(Err(AuthError::BusinessRecordMissing));
        };
        if a.price_minor != l.expected_price_minor || a.portion_micros != l.expected_portion_micros
        {
            return Ok(Err(AuthError::PriceChanged));
        }
        let Some(qty) = a
            .portion_micros
            .checked_mul(l.portions)
            .filter(|n| qty_ok(*n))
        else {
            return Ok(Err(AuthError::InvalidBusinessInput));
        };
        let Some(line_total) = a
            .price_minor
            .checked_mul(l.portions)
            .filter(|n| amount_ok(*n))
        else {
            return Ok(Err(AuthError::InvalidBusinessInput));
        };
        let Some(new_total) = total.checked_add(line_total).filter(|n| amount_ok(*n)) else {
            return Ok(Err(AuthError::InvalidBusinessInput));
        };
        total = new_total;
        if !left.contains_key(&l.material_id) {
            left.insert(l.material_id.clone(), balance(tx, &l.material_id)?);
        }
        let (stock, value) = left
            .get_mut(&l.material_id)
            .ok_or(DatabaseError::OperationFailed)?;
        let cost = if a.auto_deduct {
            if *stock < qty || *value < 0 {
                return Ok(Err(AuthError::InsufficientStock));
            }
            let Some(cost) = rounded(i128::from(*value) * i128::from(qty), *stock) else {
                return Ok(Err(AuthError::InvalidBusinessInput));
            };
            *stock -= qty;
            *value -= cost;
            Some(cost)
        } else {
            // Manual consumption is valued but not issued again. If the stock is
            // empty use the last receipt; absent any known cost, record NULL.
            let (actual_stock, actual_value) = balance(tx, &l.material_id)?;
            let basis = if actual_stock > 0 {
                Some((actual_stock, actual_value))
            } else {
                tx.query_row("SELECT quantity_delta_microunits,value_delta_minor FROM inventory_transactions WHERE inventory_item_id=?1 AND reason IN ('purchase','opening') AND quantity_delta_microunits>0 ORDER BY rowid DESC LIMIT 1",[&l.material_id],|r|Ok((r.get(0)?,r.get(1)?))).optional()?
            };
            match basis {
                Some((q, v)) => {
                    let Some(cost) = rounded(i128::from(v) * i128::from(qty), q) else {
                        return Ok(Err(AuthError::InvalidBusinessInput));
                    };
                    Some(cost)
                }
                None => None,
            }
        };
        addon_plan.push(PlannedAddon {
            material: a.material_id,
            name: a.name,
            portions: l.portions,
            portion_micros: a.portion_micros,
            price: a.price_minor,
            total: line_total,
            cost,
            auto: a.auto_deduct,
            qty,
        });
    }
    if total != expected {
        return Ok(Err(AuthError::PriceChanged));
    }
    // All business validation above, before writes. SQL errors roll back the native transaction.
    let order = id();
    let inv = id();
    tx.execute(
        "INSERT INTO orders(id,opened_at) VALUES(?1,strftime('%Y-%m-%dT%H:%M:%fZ','now'))",
        [&order],
    )?;
    tx.execute("INSERT INTO invoices(id,order_id,business_date,issued_at,currency,total_minor) VALUES(?1,?2,?3,strftime('%Y-%m-%dT%H:%M:%fZ','now'),'EGP',?4)",params![inv,order,date,total])?;
    for l in plan {
        let line = id();
        tx.execute("INSERT INTO order_items(id,order_id,variant_id,quantity_microunits,unit_price_minor) VALUES(?1,?2,?3,?4,?5)",params![id(),order,l.variant,l.qty,l.price])?;
        tx.execute("INSERT INTO invoice_items(id,invoice_id,variant_id,name_snapshot,unit_snapshot,quantity_microunits,unit_price_minor,total_minor,historical_cost_minor,cost_estimated) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",params![line,inv,l.variant,l.name,l.unit,l.qty,l.price,l.total,l.cost,l.estimated])?;
        for (material, qty, value) in l.usage {
            move_stock(tx, &material, -qty, -value, "sale", None, Some(&line))?;
        }
    }
    for a in addon_plan {
        let line = id();
        tx.execute("INSERT INTO order_addons(id,order_id,inventory_item_id,portions,portion_micros,unit_price_minor) VALUES(?1,?2,?3,?4,?5,?6)",params![id(),order,a.material,a.portions,a.portion_micros,a.price])?;
        let portions = a
            .portions
            .checked_mul(MICRO)
            .ok_or(DatabaseError::OperationFailed)?;
        tx.execute("INSERT INTO invoice_items(id,invoice_id,variant_id,name_snapshot,unit_snapshot,quantity_microunits,unit_price_minor,total_minor,historical_cost_minor,cost_estimated,addon_inventory_item_id,addon_portion_micros) VALUES(?1,?2,NULL,?3,NULL,?4,?5,?6,?7,?8,?9,?10)",params![line,inv,a.name,portions,a.price,a.total,a.cost,!a.auto,a.material,a.portion_micros])?;
        if a.auto {
            move_stock(
                tx,
                &a.material,
                -a.qty,
                -a.cost.ok_or(DatabaseError::OperationFailed)?,
                "sale",
                None,
                Some(&line),
            )?;
        }
    }
    tx.execute("INSERT INTO payments(id,invoice_id,amount_minor,method,received_at) VALUES(?1,?2,?3,'cash',strftime('%Y-%m-%dT%H:%M:%fZ','now'))",params![id(),inv,total])?;
    audit_entity(tx, actor, "invoice.created", &inv)?;
    Ok(Ok(Reply::Invoice(invoice(tx, &inv)?)))
}
fn refund(tx: &Transaction<'_>, actor: &str, original: &str, date: &str) -> Domain<Reply> {
    if !date_ok(date) {
        return Ok(Err(AuthError::InvalidBusinessInput));
    }
    let Some((total, reversal)) = tx
        .query_row(
            "SELECT total_minor,reversal_of FROM invoices WHERE id=?1",
            [original],
            |r| Ok((r.get::<_, i64>(0)?, r.get::<_, Option<String>>(1)?)),
        )
        .optional()?
    else {
        return Ok(Err(AuthError::BusinessRecordMissing));
    };
    if reversal.is_some()
        || total <= 0
        || tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM invoices WHERE reversal_of=?1)",
            [original],
            |r| r.get::<_, bool>(0),
        )?
    {
        return Ok(Err(AuthError::AlreadyReversed));
    }
    // Only cash sales from this workflow may be reversed here.
    let paid: i64 = tx.query_row(
        "SELECT COALESCE(SUM(amount_minor),0) FROM payments WHERE invoice_id=?1 AND method='cash'",
        [original],
        |r| r.get(0),
    )?;
    if paid != total {
        return Ok(Err(AuthError::InvalidBusinessInput));
    }
    let mut q = tx.prepare("SELECT id FROM invoice_items WHERE invoice_id=?1 ORDER BY rowid")?;
    let lines = q
        .query_map([original], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut planned = Vec::new();
    let mut restored = BTreeMap::<String, (i64, i64)>::new();
    for line in lines {
        let mut q=tx.prepare("SELECT inventory_item_id,-quantity_delta_microunits,-value_delta_minor FROM inventory_transactions WHERE invoice_item_id=?1 AND reason='sale'")?;
        let usage = q
            .query_map([&line], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, i64>(2)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        for (mat, qty, cost) in &usage {
            if !restored.contains_key(mat) {
                restored.insert(mat.clone(), balance(tx, mat)?);
            }
            let state = restored
                .get_mut(mat)
                .ok_or(DatabaseError::OperationFailed)?;
            let Some(stock) = state.0.checked_add(*qty).filter(|n| qty_ok(*n)) else {
                return Ok(Err(AuthError::InvalidBusinessInput));
            };
            let Some(value) = state.1.checked_add(*cost).filter(|n| amount_ok(*n)) else {
                return Ok(Err(AuthError::InvalidBusinessInput));
            };
            *state = (stock, value);
        }
        planned.push((line, usage));
    }
    let inv = id();
    tx.execute("INSERT INTO invoices(id,order_id,reversal_of,business_date,issued_at,currency,total_minor) SELECT ?1,order_id,id,?2,strftime('%Y-%m-%dT%H:%M:%fZ','now'),currency,-total_minor FROM invoices WHERE id=?3",params![inv,date,original])?;
    for (original_line, usage) in planned {
        let line = id();
        tx.execute("INSERT INTO invoice_items(id,invoice_id,variant_id,name_snapshot,unit_snapshot,quantity_microunits,unit_price_minor,total_minor,historical_cost_minor,cost_estimated,addon_inventory_item_id,addon_portion_micros) SELECT ?1,?2,variant_id,name_snapshot,unit_snapshot,quantity_microunits,-unit_price_minor,-total_minor,-historical_cost_minor,cost_estimated,addon_inventory_item_id,addon_portion_micros FROM invoice_items WHERE id=?3",params![line,inv,original_line])?;
        for (mat, qty, cost) in usage {
            move_stock(tx, &mat, qty, cost, "sale_reversal", None, Some(&line))?;
        }
    }
    tx.execute("INSERT INTO payments(id,invoice_id,amount_minor,method,received_at) VALUES(?1,?2,?3,'cash',strftime('%Y-%m-%dT%H:%M:%fZ','now'))",params![id(),inv,-total])?;
    audit_entity(tx, actor, "invoice.reversed", &inv)?;
    Ok(Ok(Reply::Invoice(invoice(tx, &inv)?)))
}

impl Auth {
    pub fn business_action(&self, action: BusinessAction) -> Result<Reply, AuthError> {
        use BusinessAction::*;
        let required: &[&str] = match &action {
            Inventory | WasteRecords { .. } => &["inventory.read"],
            Addons => &["pos.sell"],
            ConfigureAddon { .. } => &["inventory.read", "inventory.adjust", "products.manage"],
            Waste { .. } => &["inventory.read", "inventory.adjust"],
            AddMaterial { .. } | AddPack { .. } | Opening { .. } | Issue { .. } => {
                &["inventory.read", "inventory.adjust"]
            }
            Purchases { .. } => &["purchases.read"],
            Purchase { .. } => &["purchases.manage"],
            Catalog => &["products.read"],
            ProductDetails | SaveProduct { .. } => &["products.read", "products.manage"],
            Checkout { .. } => &["pos.sell"],
            Expenses { .. } => &["expenses.read"],
            AddExpense { .. } => &["expenses.manage"],
            SalesReport { .. } => &["reports.sales.read"],
            ProfitReport { .. } => &["reports.sales.read", "reports.profit.read"],
            Refund { .. } => &["pos.sell", "pos.refund"],
        };
        self.authorized(required,|tx,actor| {
            match action {
                Inventory=>Ok(Ok(Reply::Inventory(materials(tx)?))),
                AddMaterial{name,base_unit,discrete}=>{
                    if !text_ok(&name)||!text_ok(&base_unit){return Ok(Err(AuthError::InvalidBusinessInput));}
                    let name=name.trim();let base=base_unit.trim();
                    if tx.query_row("SELECT EXISTS(SELECT 1 FROM inventory_items WHERE name=?1)",[name],|r|r.get::<_,bool>(0))? {return Ok(Err(AuthError::DuplicateBusinessName));}
                    let mat=id();let u=unit(tx,base)?;
                    tx.execute("INSERT INTO inventory_items(id,unit_id,name,discrete) VALUES(?1,?2,?3,?4)",params![mat,u,name,discrete])?;
                    tx.execute("INSERT INTO stock_units(id,inventory_item_id,name,parent_count,base_factor) VALUES(?1,?1,?2,1,1)",params![mat,base])?;
                    audit_entity(tx,actor,"inventory.created",&mat)?;Ok(Ok(Reply::Saved(mat)))
                }
                ConfigureAddon{material_id,enabled,portion_micros,price_minor,auto_deduct}=>{
                    let Some(pack)=lookup_pack(tx,&material_id)? else{return Ok(Err(AuthError::BusinessRecordMissing));};
                    if pack.material!=material_id || enabled && (!qty_ok(portion_micros)||!amount_ok(price_minor)||pack.discrete&&portion_micros%MICRO!=0) {return Ok(Err(AuthError::InvalidBusinessInput));}
                    tx.execute("UPDATE inventory_items SET is_addon=?1,addon_portion_micros=?2,addon_price_minor=?3,addon_auto_deduct=?4 WHERE id=?5",params![enabled,if enabled{portion_micros}else{0},if enabled{price_minor}else{0},enabled&&auto_deduct,material_id])?;
                    audit_entity(tx,actor,"inventory.addon_configured",&material_id)?;Ok(Ok(Reply::Done))
                }
                Addons=>Ok(Ok(Reply::Addons(addons(tx)?))),
                WasteRecords{date}=>if date_ok(&date){Ok(Ok(Reply::WasteRecords(waste_records(tx,&date)?)))}else{Ok(Err(AuthError::InvalidBusinessInput))},
                Waste{pack_id,quantity_micros,reason,date}=>{
                    if !text_ok(&reason)||!date_ok(&date){return Ok(Err(AuthError::InvalidBusinessInput));}
                    let Some(pack)=lookup_pack(tx,&pack_id)? else{return Ok(Err(AuthError::BusinessRecordMissing));};
                    let Some(qty)=convert(&pack,quantity_micros) else{return Ok(Err(AuthError::InvalidBusinessInput));};
                    let (stock,value)=balance(tx,&pack.material)?;
                    if stock<qty||value<0{return Ok(Err(AuthError::InsufficientStock));}
                    let cost=rounded(i128::from(value)*i128::from(qty),stock).ok_or(DatabaseError::OperationFailed)?;
                    let movement=move_stock(tx,&pack.material,-qty,-cost,"waste",None,None)?;
                    let name:String=tx.query_row("SELECT name FROM inventory_items WHERE id=?1",[&pack.material],|r|r.get(0))?;
                    let actor_name:String=tx.query_row("SELECT display_name FROM users WHERE id=?1",[actor],|r|r.get(0))?;
                    let waste=id();
                    tx.execute("INSERT INTO stock_waste(id,movement_id,inventory_item_id,actor_id,actor_name,business_date,reason,material_name,pack_name,pack_quantity_micros,cost_minor,recorded_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,strftime('%Y-%m-%dT%H:%M:%fZ','now'))",params![waste,movement,pack.material,actor,actor_name,date,reason.trim(),name,pack.name,quantity_micros,cost])?;
                    audit_entity(tx,actor,"inventory.waste_recorded",&waste)?;Ok(Ok(Reply::Saved(waste)))
                }
                AddPack{parent_id,name,count}=>{
                    let Some(parent)=lookup_pack(tx,&parent_id)? else{return Ok(Err(AuthError::BusinessRecordMissing));};
                    if !text_ok(&name)||count<2{return Ok(Err(AuthError::InvalidBusinessInput));}
                    let Some(factor)=parent.factor.checked_mul(count).filter(|n|*n<=1_000_000) else{return Ok(Err(AuthError::InvalidBusinessInput));};
                    let name=name.trim();
                    if tx.query_row("SELECT EXISTS(SELECT 1 FROM stock_units WHERE inventory_item_id=?1 AND name=?2)",params![parent.material,name],|r|r.get::<_,bool>(0))? {return Ok(Err(AuthError::DuplicateBusinessName));}
                    let pack=id();
                    tx.execute("INSERT INTO stock_units(id,inventory_item_id,name,parent_id,parent_count,base_factor) VALUES(?1,?2,?3,?4,?5,?6)",params![pack,parent.material,name,parent_id,count,factor])?;
                    audit_entity(tx,actor,"inventory.pack_created",&pack)?;Ok(Ok(Reply::Saved(pack)))
                }
                Opening{pack_id,quantity_micros,total_minor}=>{
                    let Some(pack)=lookup_pack(tx,&pack_id)? else{return Ok(Err(AuthError::BusinessRecordMissing));};
                    let Some(qty)=convert(&pack,quantity_micros) else{return Ok(Err(AuthError::InvalidBusinessInput));};
                    if !amount_ok(total_minor)||tx.query_row("SELECT EXISTS(SELECT 1 FROM inventory_transactions WHERE inventory_item_id=?1)",[&pack.material],|r|r.get::<_,bool>(0))? {return Ok(Err(AuthError::InvalidBusinessInput));}
                    move_stock(tx,&pack.material,qty,total_minor,"opening",None,None)?;
                    audit_entity(tx,actor,"inventory.opening",&pack.material)?;Ok(Ok(Reply::Done))
                }
                Issue{pack_id,quantity_micros}=>{
                    let Some(pack)=lookup_pack(tx,&pack_id)? else{return Ok(Err(AuthError::BusinessRecordMissing));};
                    let Some(qty)=convert(&pack,quantity_micros) else{return Ok(Err(AuthError::InvalidBusinessInput));};
                    let (stock,value)=balance(tx,&pack.material)?;
                    if stock<qty || value<0 {return Ok(Err(AuthError::InsufficientStock));}
                    let cost=rounded(i128::from(value)*i128::from(qty),stock).ok_or(DatabaseError::OperationFailed)?;
                    move_stock(tx,&pack.material,-qty,-cost,"manual_issue",None,None)?;
                    audit_entity(tx,actor,"inventory.manual_issue",&pack.material)?;Ok(Ok(Reply::Done))
                }
                Purchases{date}=>if date_ok(&date){Ok(Ok(Reply::Purchases(purchases(tx,&date)?)))}else{Ok(Err(AuthError::InvalidBusinessInput))},
                Purchase{pack_id,quantity_micros,total_minor,supplier,date}=>{
                    let Some(pack)=lookup_pack(tx,&pack_id)? else{return Ok(Err(AuthError::BusinessRecordMissing));};
                    let Some(qty)=convert(&pack,quantity_micros) else{return Ok(Err(AuthError::InvalidBusinessInput));};
                    let (stock,value)=balance(tx,&pack.material)?;
                    if !text_ok(&supplier)||!date_ok(&date)||!amount_ok(total_minor)||stock<0||value<0||!stock.checked_add(qty).is_some_and(qty_ok)||!value.checked_add(total_minor).is_some_and(amount_ok){return Ok(Err(AuthError::InvalidBusinessInput));}
                    let supplier=supplier.trim();
                    let supplier_id=match tx.query_row("SELECT id FROM suppliers WHERE name=?1 ORDER BY id LIMIT 1",[supplier],|r|r.get::<_,String>(0)).optional()? {
                        Some(s)=>s,None=>{let s=id();tx.execute("INSERT INTO suppliers(id,name) VALUES(?1,?2)",params![s,supplier])?;s}
                    };
                    let purchase=id();let line=id();
                    tx.execute("INSERT INTO purchases(id,supplier_id,business_date,recorded_at,currency) VALUES(?1,?2,?3,strftime('%Y-%m-%dT%H:%M:%fZ','now'),'EGP')",params![purchase,supplier_id,date])?;
                    tx.execute("INSERT INTO purchase_items(id,purchase_id,inventory_item_id,quantity_microunits,total_minor,pack_name,pack_quantity_microunits) VALUES(?1,?2,?3,?4,?5,?6,?7)",params![line,purchase,pack.material,qty,total_minor,pack.name,quantity_micros])?;
                    move_stock(tx,&pack.material,qty,total_minor,"purchase",Some(&line),None)?;
                    audit_entity(tx,actor,"purchase.created",&purchase)?;Ok(Ok(Reply::Saved(purchase)))
                }
                Catalog=>Ok(Ok(Reply::Catalog(catalog(tx)?.into_iter().map(|d|d.product).collect()))),
                ProductDetails=>Ok(Ok(Reply::ProductDetails(catalog(tx)?))),
                SaveProduct{variant_id,name,unit:label,price_minor,manual_cost_minor,extra_cost_minor,auto_deduct,ingredients}=>{
                    if !text_ok(&name)||!text_ok(&label)||!qty_ok(price_minor)||!amount_ok(manual_cost_minor)||!amount_ok(extra_cost_minor)||ingredients.len()>100||auto_deduct&&ingredients.is_empty(){return Ok(Err(AuthError::InvalidBusinessInput));}
                    let name=name.trim();let label=label.trim();
                    let mut recipe=BTreeMap::<String,i64>::new();
                    for line in ingredients {
                        let Some(pack)=lookup_pack(tx,&line.pack_id)? else{return Ok(Err(AuthError::BusinessRecordMissing));};
                        let Some(qty)=convert(&pack,line.quantity_micros) else{return Ok(Err(AuthError::InvalidBusinessInput));};
                        let Some(sum)=recipe.get(&pack.material).copied().unwrap_or(0).checked_add(qty).filter(|n|qty_ok(*n)) else{return Ok(Err(AuthError::InvalidBusinessInput));};
                        recipe.insert(pack.material,sum);
                    }
                    let existing=if let Some(ref v)=variant_id {
                        let Some(p)=tx.query_row("SELECT product_id FROM product_variants WHERE id=?1",[v],|r|r.get::<_,String>(0)).optional()? else{return Ok(Err(AuthError::BusinessRecordMissing));};
                        Some(p)
                    }else{None};
                    if tx.query_row("SELECT EXISTS(SELECT 1 FROM products WHERE name=?1 AND id IS NOT ?2)",params![name,existing],|r|r.get::<_,bool>(0))?{return Ok(Err(AuthError::DuplicateBusinessName));}
                    let u=unit(tx,label)?;let variant=variant_id.unwrap_or_else(id);
                    if let Some(p)=existing {
                        tx.execute("UPDATE products SET name=?1 WHERE id=?2",params![name,p])?;
                        tx.execute("UPDATE product_variants SET unit_id=?1,price_minor=?2,manual_cost_minor=?3,extra_cost_minor=?4,auto_deduct=?5 WHERE id=?6",params![u,price_minor,manual_cost_minor,extra_cost_minor,auto_deduct,variant])?;
                    }else{
                        let p=id();
                        tx.execute("INSERT INTO products(id,name) VALUES(?1,?2)",params![p,name])?;
                        tx.execute("INSERT INTO product_variants(id,product_id,unit_id,name,price_minor,manual_cost_minor,extra_cost_minor,auto_deduct) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",params![variant,p,u,label,price_minor,manual_cost_minor,extra_cost_minor,auto_deduct])?;
                    }
                    let r=id();
                    tx.execute("INSERT INTO recipes(id,variant_id,version) SELECT ?1,?2,COALESCE(MAX(version),0)+1 FROM recipes WHERE variant_id=?2",params![r,variant])?;
                    for (mat,qty) in recipe {tx.execute("INSERT INTO recipe_ingredients(recipe_id,inventory_item_id,quantity_microunits) VALUES(?1,?2,?3)",params![r,mat,qty])?;}
                    audit_entity(tx,actor,"product.saved",&variant)?;Ok(Ok(Reply::Saved(variant)))
                }
                Checkout{lines,addons,expected_total_minor,date}=>checkout(tx,actor,lines,addons,expected_total_minor,&date),
                Expenses{date}=>if date_ok(&date){Ok(Ok(Reply::Expenses(expenses(tx,&date)?)))}else{Ok(Err(AuthError::InvalidBusinessInput))},
                AddExpense{name,amount_minor,date}=>{
                    if !text_ok(&name)||!qty_ok(amount_minor)||!date_ok(&date){return Ok(Err(AuthError::InvalidBusinessInput));}
                    let exp=id();
                    tx.execute("INSERT INTO expenses(id,name,business_date,recorded_at,currency,amount_minor) VALUES(?1,?2,?3,strftime('%Y-%m-%dT%H:%M:%fZ','now'),'EGP',?4)",params![exp,name.trim(),date,amount_minor])?;
                    audit_entity(tx,actor,"expense.created",&exp)?;Ok(Ok(Reply::Saved(exp)))
                }
                SalesReport{date}=>if date_ok(&date){Ok(Ok(Reply::SalesReport(sales_report(tx,&date)?)))}else{Ok(Err(AuthError::InvalidBusinessInput))},
                ProfitReport{date}=>if date_ok(&date){Ok(Ok(Reply::ProfitReport(profit_report(tx,&date)?)))}else{Ok(Err(AuthError::InvalidBusinessInput))},
                Refund{invoice_id,date}=>refund(tx,actor,&invoice_id,&date),
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{auth::UserEdit, Database};
    use std::sync::Arc;
    const DATE: &str = "2026-01-01";
    fn saved(reply: Reply) -> String {
        match reply {
            Reply::Saved(id) => id,
            _ => panic!("expected saved ID"),
        }
    }
    fn material(auth: &Auth, name: &str, discrete: bool) -> String {
        saved(
            auth.business_action(BusinessAction::AddMaterial {
                name: name.into(),
                base_unit: "base".into(),
                discrete,
            })
            .unwrap(),
        )
    }
    fn pack(auth: &Auth, parent: &str, name: &str, count: i64) -> String {
        saved(
            auth.business_action(BusinessAction::AddPack {
                parent_id: parent.into(),
                name: name.into(),
                count,
            })
            .unwrap(),
        )
    }
    fn receive(auth: &Auth, pack: &str, qty: i64, cost: i64) {
        auth.business_action(BusinessAction::Purchase {
            pack_id: pack.into(),
            quantity_micros: qty,
            total_minor: cost,
            supplier: "Fixture supplier".into(),
            date: DATE.into(),
        })
        .unwrap();
    }
    #[allow(clippy::too_many_arguments)] // Compact synthetic fixture factory.
    fn product(
        auth: &Auth,
        variant_id: Option<String>,
        name: &str,
        selected: &str,
        qty: i64,
        auto: bool,
        price: i64,
        manual: i64,
        extra: i64,
    ) -> String {
        saved(
            auth.business_action(BusinessAction::SaveProduct {
                variant_id,
                name: name.into(),
                unit: "cup".into(),
                price_minor: price,
                manual_cost_minor: manual,
                extra_cost_minor: extra,
                auto_deduct: auto,
                ingredients: vec![IngredientInput {
                    pack_id: selected.into(),
                    quantity_micros: qty,
                }],
            })
            .unwrap(),
        )
    }
    fn sell(auth: &Auth, variant: &str, qty: i64, total: i64) -> Result<Invoice, AuthError> {
        match auth.business_action(BusinessAction::Checkout {
            lines: vec![SaleLine {
                variant_id: variant.into(),
                quantity_micros: qty,
            }],
            addons: vec![],
            expected_total_minor: total,
            date: DATE.into(),
        })? {
            Reply::Invoice(i) => Ok(i),
            _ => panic!("expected invoice"),
        }
    }
    fn fixture() -> (tempfile::TempDir, Arc<Database>, Auth, String) {
        let dir = tempfile::tempdir().unwrap();
        let db = Arc::new(Database::new(dir.path().into()));
        let auth = Auth::new(db.clone());
        let password = id();
        auth.setup("Fixture owner", "owner", &password, &password)
            .unwrap();
        (dir, db, auth, password)
    }
    #[test]
    fn nested_pack_weighted_cost_and_optional_deduction() {
        let (_dir, db, auth, _pw) = fixture();
        let tea = material(&auth, "Tea fixture", true);
        let bx = pack(&auth, &tea, "box", 100);
        let carton = pack(&auth, &bx, "carton", 10);
        receive(&auth, &carton, MICRO, 150_000); // 1000 at EGP 1.50
        let v = product(&auth, None, "Tea cup", &tea, MICRO, true, 1000, 500, 0);
        let first = sell(&auth, &v, 2 * MICRO, 2000).unwrap();
        assert_eq!(
            db.transaction(|tx| balance(tx, &tea)).unwrap(),
            (998 * MICRO, 149700)
        );
        receive(&auth, &bx, MICRO, 20_000);
        sell(&auth, &v, MICRO, 1000).unwrap();
        let expected = rounded(169700, 1098).unwrap();
        assert_eq!(
            db.transaction(|tx| balance(tx, &tea)).unwrap(),
            (1097 * MICRO, 169700 - expected)
        );
        // Disable automation while preserving the recipe and independent manual estimate.
        product(
            &auth,
            Some(v.clone()),
            "Tea cup",
            &tea,
            MICRO,
            false,
            1000,
            500,
            0,
        );
        sell(&auth, &v, MICRO, 1000).unwrap();
        assert_eq!(
            db.transaction(|tx| balance(tx, &tea)).unwrap(),
            (1097 * MICRO, 169700 - expected)
        );
        auth.business_action(BusinessAction::Issue {
            pack_id: tea.clone(),
            quantity_micros: MICRO,
        })
        .unwrap();
        // Return the original sale at its historical cost, not today's average.
        auth.business_action(BusinessAction::Refund {
            invoice_id: first.id.clone(),
            date: DATE.into(),
        })
        .unwrap();
        let report = match auth
            .business_action(BusinessAction::ProfitReport { date: DATE.into() })
            .unwrap()
        {
            Reply::ProfitReport(p) => p,
            _ => panic!(),
        };
        assert_eq!(report.sales_minor, 2000);
        assert_eq!(report.cogs_minor, expected + 500);
        assert_eq!(report.purchases_minor, 170000);
        assert_eq!(report.net_minor, 2000 - expected - 500);
        assert_eq!(report.cash_flow_minor, -168000);
        assert_eq!(report.estimated_lines, 1);
        assert_eq!(
            auth.business_action(BusinessAction::Refund {
                invoice_id: first.id,
                date: DATE.into()
            })
            .unwrap_err(),
            AuthError::AlreadyReversed
        );
    }
    #[test]
    fn checkout_atomic_when_shared_stock_is_insufficient_and_rejects_stale_price() {
        let (_dir, db, auth, _pw) = fixture();
        let tea = material(&auth, "Tea", true);
        auth.business_action(BusinessAction::Opening {
            pack_id: tea.clone(),
            quantity_micros: 2 * MICRO,
            total_minor: 300,
        })
        .unwrap();
        let a = product(&auth, None, "A", &tea, MICRO, true, 1000, 0, 0);
        let b = product(&auth, None, "B", &tea, 2 * MICRO, true, 2000, 0, 0);
        let result = auth.business_action(BusinessAction::Checkout {
            lines: vec![
                SaleLine {
                    variant_id: a.clone(),
                    quantity_micros: MICRO,
                },
                SaleLine {
                    variant_id: b,
                    quantity_micros: MICRO,
                },
            ],
            addons: vec![],
            expected_total_minor: 3000,
            date: DATE.into(),
        });
        assert_eq!(result.unwrap_err(), AuthError::InsufficientStock);
        assert_eq!(
            sell(&auth, &a, MICRO, 999).unwrap_err(),
            AuthError::PriceChanged
        );
        assert_eq!(
            sell(&auth, &a, MICRO / 2, 500).unwrap_err(),
            AuthError::InvalidBusinessInput
        );
        assert_eq!(
            db.transaction(|tx| balance(tx, &tea)).unwrap(),
            (2 * MICRO, 300)
        );
        let r = match auth
            .business_action(BusinessAction::SalesReport { date: DATE.into() })
            .unwrap()
        {
            Reply::SalesReport(r) => r,
            _ => panic!(),
        };
        assert!(r.invoices.is_empty());
        // A full box can be sold by linking a quantity expressed in the package unit.
        let box_id = pack(&auth, &tea, "box", 2);
        let variant = product(&auth, None, "Box", &box_id, MICRO, true, 2500, 200, 25);
        sell(&auth, &variant, MICRO, 2500).unwrap();
        assert_eq!(db.transaction(|tx| balance(tx, &tea)).unwrap(), (0, 0));
        let r = match auth
            .business_action(BusinessAction::ProfitReport { date: DATE.into() })
            .unwrap()
        {
            Reply::ProfitReport(r) => r,
            _ => panic!(),
        };
        assert_eq!(r.cogs_minor, 325);
        assert_eq!(r.purchases_minor, 0);
    }
    #[test]
    fn weighted_sales_operating_expenses_permission_and_backup() {
        let (_dir, db, auth, password) = fixture();
        let beans = material(&auth, "Beans", false);
        let kilo = pack(&auth, &beans, "kilo", 1000);
        receive(&auth, &kilo, MICRO, 30_000);
        let v = product(&auth, None, "Beans kilo", &kilo, MICRO, true, 60_000, 0, 0);
        sell(&auth, &v, MICRO / 4, 15_000).unwrap();
        auth.business_action(BusinessAction::AddExpense {
            name: "Fixture expense".into(),
            amount_minor: 500,
            date: DATE.into(),
        })
        .unwrap();
        let r = match auth
            .business_action(BusinessAction::ProfitReport { date: DATE.into() })
            .unwrap()
        {
            Reply::ProfitReport(r) => r,
            _ => panic!(),
        };
        assert_eq!(
            (r.sales_minor, r.cogs_minor, r.net_minor, r.cash_flow_minor),
            (15000, 7500, 7000, -15500)
        );
        auth.save_user(UserEdit {
            id: None,
            username: "cashier",
            display_name: "Fixture cashier",
            roles: &["cashier".into()],
            active: true,
            password: Some(&password),
        })
        .unwrap();
        let cashier = Auth::new(db.clone());
        cashier.login("cashier", &password).unwrap();
        assert_eq!(
            cashier
                .business_action(BusinessAction::Inventory)
                .unwrap_err(),
            AuthError::Forbidden
        );
        assert_eq!(
            cashier
                .business_action(BusinessAction::ProductDetails)
                .unwrap_err(),
            AuthError::Forbidden
        );
        assert_eq!(
            cashier
                .business_action(BusinessAction::ProfitReport { date: DATE.into() })
                .unwrap_err(),
            AuthError::Forbidden
        );
        assert!(matches!(
            cashier.business_action(BusinessAction::Catalog),
            Ok(Reply::Catalog(_))
        ));
        let mut archive = Vec::new();
        db.write_backup(&mut archive).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let restored = Arc::new(Database::new(dir.path().into()));
        restored
            .restore_prepared(restored.prepare_backup(&mut archive.as_slice()).unwrap())
            .unwrap();
        let reopened = Auth::new(restored.clone());
        reopened.login("owner", &password).unwrap();
        assert_eq!(
            restored.transaction(|tx| balance(tx, &beans)).unwrap(),
            (750 * MICRO, 22500)
        );
        assert!(
            matches!(reopened.business_action(BusinessAction::ProfitReport{date:DATE.into()}),Ok(Reply::ProfitReport(p)) if p.net_minor==7000)
        );
    }
    fn configure(auth: &Auth, material: &str, price: i64, auto: bool, enabled: bool) {
        auth.business_action(BusinessAction::ConfigureAddon {
            material_id: material.into(),
            enabled,
            portion_micros: 20 * MICRO,
            price_minor: price,
            auto_deduct: auto,
        })
        .unwrap();
    }
    fn sell_addon(
        auth: &Auth,
        variant: &str,
        material: &str,
        portions: i64,
        price: i64,
        expected: i64,
    ) -> Result<Invoice, AuthError> {
        match auth.business_action(BusinessAction::Checkout {
            lines: vec![SaleLine {
                variant_id: variant.into(),
                quantity_micros: MICRO,
            }],
            addons: vec![AddonSale {
                material_id: material.into(),
                portions,
                expected_price_minor: price,
                expected_portion_micros: 20 * MICRO,
            }],
            expected_total_minor: expected,
            date: DATE.into(),
        })? {
            Reply::Invoice(i) => Ok(i),
            _ => panic!("invoice expected"),
        }
    }
    #[test]
    fn inventory_addon_shares_stock_and_reversal_preserves_snapshot() {
        let (_dir, db, auth, _pw) = fixture();
        let sauce = material(&auth, "Sauce", false);
        receive(&auth, &sauce, 100 * MICRO, 10000);
        let drink = product(&auth, None, "Drink", &sauce, 10 * MICRO, true, 3000, 0, 0);
        configure(&auth, &sauce, 1500, true, true);
        assert!(
            matches!(auth.business_action(BusinessAction::Addons).unwrap(),Reply::Addons(a) if a.len()==1&&a[0].material_id==sauce)
        );
        // Product and add-on reserve the same stock, so five portions + drink cannot fit.
        assert_eq!(
            sell_addon(&auth, &drink, &sauce, 5, 1500, 10500).unwrap_err(),
            AuthError::InsufficientStock
        );
        assert_eq!(
            sell_addon(&auth, &drink, &sauce, 1, 1400, 4400).unwrap_err(),
            AuthError::PriceChanged
        );
        assert_eq!(
            db.transaction(|tx| balance(tx, &sauce)).unwrap(),
            (100 * MICRO, 10000)
        );
        let inv = sell_addon(&auth, &drink, &sauce, 2, 1500, 6000).unwrap();
        assert_eq!(inv.items.len(), 2);
        assert!(inv.items[1].is_addon);
        assert_eq!(inv.items[1].total_minor, 3000);
        assert_eq!(
            db.transaction(|tx| balance(tx, &sauce)).unwrap(),
            (50 * MICRO, 5000)
        );
        let r = db.transaction(|tx| profit_report(tx, DATE)).unwrap();
        assert_eq!(
            (
                r.sales_minor,
                r.cogs_minor,
                r.addon_sales_minor,
                r.addon_cost_minor,
                r.net_minor
            ),
            (6000, 5000, 3000, 4000, 1000)
        );
        // Disable and change the add-on after the sale; refunds still use original values.
        configure(&auth, &sauce, 0, false, false);
        assert_eq!(
            sell_addon(&auth, &drink, &sauce, 1, 1500, 4500).unwrap_err(),
            AuthError::BusinessRecordMissing
        );
        let reversal = auth
            .business_action(BusinessAction::Refund {
                invoice_id: inv.id,
                date: DATE.into(),
            })
            .unwrap();
        assert!(
            matches!(reversal,Reply::Invoice(i) if i.items[1].is_addon&&i.items[1].total_minor == -3000)
        );
        assert_eq!(
            db.transaction(|tx| balance(tx, &sauce)).unwrap(),
            (100 * MICRO, 10000)
        );
        let r = db.transaction(|tx| profit_report(tx, DATE)).unwrap();
        assert_eq!(
            (
                r.sales_minor,
                r.cogs_minor,
                r.addon_sales_minor,
                r.addon_cost_minor
            ),
            (0, 0, 0, 0)
        );
    }
    #[test]
    fn manual_free_addon_and_waste_cost_are_separate_from_cash_and_sales() {
        let (_dir, db, auth, pw) = fixture();
        let sauce = material(&auth, "Sauce", false);
        receive(&auth, &sauce, 100 * MICRO, 10000);
        let drink = product(
            &auth,
            None,
            "Drink",
            &sauce,
            10 * MICRO,
            false,
            4000,
            500,
            0,
        );
        configure(&auth, &sauce, 0, false, true);
        sell_addon(&auth, &drink, &sauce, 1, 0, 4000).unwrap();
        assert_eq!(
            db.transaction(|tx| balance(tx, &sauce)).unwrap(),
            (100 * MICRO, 10000)
        );
        auth.business_action(BusinessAction::Issue {
            pack_id: sauce.clone(),
            quantity_micros: 20 * MICRO,
        })
        .unwrap();
        auth.business_action(BusinessAction::Waste {
            pack_id: sauce.clone(),
            quantity_micros: 10 * MICRO,
            reason: "Spilled".into(),
            date: DATE.into(),
        })
        .unwrap();
        assert_eq!(
            db.transaction(|tx| balance(tx, &sauce)).unwrap(),
            (70 * MICRO, 7000)
        );
        let r = db.transaction(|tx| profit_report(tx, DATE)).unwrap();
        assert_eq!(
            (
                r.sales_minor,
                r.cogs_minor,
                r.waste_minor,
                r.net_minor,
                r.cash_flow_minor
            ),
            (4000, 2500, 1000, 500, -6000)
        );
        assert!(
            matches!(auth.business_action(BusinessAction::WasteRecords{date:DATE.into()}).unwrap(),Reply::WasteRecords(w) if w.len()==1&&w[0].reason=="Spilled"&&w[0].actor_name=="Fixture owner"&&w[0].cost_minor==1000)
        );
        auth.save_user(UserEdit {
            id: None,
            username: "cashier",
            display_name: "Fixture cashier",
            roles: &["cashier".into()],
            active: true,
            password: Some(&pw),
        })
        .unwrap();
        let cashier = Auth::new(db.clone());
        cashier.login("cashier", &pw).unwrap();
        assert!(matches!(
            cashier.business_action(BusinessAction::Addons),
            Ok(Reply::Addons(_))
        ));
        assert_eq!(
            cashier
                .business_action(BusinessAction::ConfigureAddon {
                    material_id: sauce.clone(),
                    enabled: false,
                    portion_micros: 0,
                    price_minor: 0,
                    auto_deduct: false
                })
                .unwrap_err(),
            AuthError::Forbidden
        );
        assert_eq!(
            cashier
                .business_action(BusinessAction::Waste {
                    pack_id: sauce,
                    quantity_micros: MICRO,
                    reason: "Spilled".into(),
                    date: DATE.into()
                })
                .unwrap_err(),
            AuthError::Forbidden
        );
        let mut archive = Vec::new();
        db.write_backup(&mut archive).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let restored = Arc::new(Database::new(dir.path().into()));
        restored
            .restore_prepared(restored.prepare_backup(&mut archive.as_slice()).unwrap())
            .unwrap();
        let reopened = Auth::new(restored);
        reopened.login("owner", &pw).unwrap();
        assert!(
            matches!(reopened.business_action(BusinessAction::ProfitReport{date:DATE.into()}),Ok(Reply::ProfitReport(p)) if p.waste_minor==1000&&p.addon_cost_minor==2000&&p.net_minor==500)
        );
    }
    #[test]
    fn ordinary_inventory_remains_ordinary_and_unknown_manual_addon_cost_is_flagged() {
        let (_dir, db, auth, _pw) = fixture();
        let sauce = material(&auth, "Sauce", false);
        let drink = product(
            &auth,
            None,
            "Drink",
            &sauce,
            10 * MICRO,
            false,
            3000,
            500,
            0,
        );
        assert!(
            matches!(auth.business_action(BusinessAction::Addons),Ok(Reply::Addons(a)) if a.is_empty())
        );
        configure(&auth, &sauce, 1000, false, true);
        sell_addon(&auth, &drink, &sauce, 1, 1000, 4000).unwrap();
        let r = db.transaction(|tx| profit_report(tx, DATE)).unwrap();
        assert_eq!((r.unknown_cost_lines, r.estimated_lines), (1, 2));
        assert_eq!(db.transaction(|tx| balance(tx, &sauce)).unwrap(), (0, 0));
    }
    #[test]
    fn schema_seven_upgrade_preserves_stock_and_invoice_values() {
        let dir = tempfile::tempdir().unwrap();
        let file = tempfile::NamedTempFile::new_in(dir.path()).unwrap();
        let mut connection = crate::connect(file.path()).unwrap();
        connection
            .pragma_update(None, "application_id", crate::APPLICATION_ID)
            .unwrap();
        crate::migrate(&mut connection, &crate::MIGRATIONS[..7]).unwrap();
        let u = id();
        let m = id();
        let i = id();
        let l = id();
        connection
            .execute(
                "INSERT INTO units(id,symbol,name) VALUES(?1,'g','gram')",
                [&u],
            )
            .unwrap();
        connection.execute("INSERT INTO inventory_items(id,unit_id,name,discrete) VALUES(?1,?2,'Old material',0)",params![m,u]).unwrap();
        connection.execute("INSERT INTO stock_units(id,inventory_item_id,name,parent_count,base_factor) VALUES(?1,?1,'gram',1,1)",[&m]).unwrap();
        connection.execute("INSERT INTO inventory_transactions(id,inventory_item_id,quantity_delta_microunits,reason,recorded_at,value_delta_minor) VALUES(?1,?2,100000000,'opening','2026-01-01',5000)",params![id(),m]).unwrap();
        connection.execute("INSERT INTO invoices(id,business_date,issued_at,currency,total_minor) VALUES(?1,?2,'2026-01-01','EGP',2000)",params![i,DATE]).unwrap();
        connection.execute("INSERT INTO invoice_items(id,invoice_id,name_snapshot,quantity_microunits,unit_price_minor,total_minor,historical_cost_minor,cost_estimated) VALUES(?1,?2,'Old drink',1000000,2000,2000,700,1)",params![l,i]).unwrap();
        crate::migrate(&mut connection, crate::MIGRATIONS).unwrap();
        let tx = connection.transaction().unwrap();
        assert!(addons(&tx).unwrap().is_empty());
        assert_eq!(balance(&tx, &m).unwrap(), (100 * MICRO, 5000));
        let r = profit_report(&tx, DATE).unwrap();
        assert_eq!(
            (
                r.sales_minor,
                r.cogs_minor,
                r.net_minor,
                r.addon_sales_minor,
                r.waste_minor
            ),
            (2000, 700, 1300, 0, 0)
        );
        assert!(!invoice(&tx, &i).unwrap().items[0].is_addon);
    }
}
