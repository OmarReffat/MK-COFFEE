use super::*;
use crate::auth::permissions_for;

const GROUPS: &[(&str, &str, &str)] = &[
    ("products.read", "products", "SELECT id,name,NULL,CASE WHEN product_type='weight' THEN 'beans' ELSE 'products' END
        FROM products p WHERE deleted_at IS NULL AND (instr(lower(name||' '||COALESCE(translated_name,'')),lower(?1))>0
        OR EXISTS(SELECT 1 FROM product_variants v WHERE v.product_id=p.id AND
            ?1 IN (printf('%.2f',v.price_minor/100.0),CAST(v.price_minor/100.0 AS TEXT),
                CASE WHEN v.price_minor%100=0 THEN CAST(v.price_minor/100 AS TEXT) END)))
        ORDER BY name LIMIT 12"),
    ("inventory.read", "inventory", "SELECT s.id,COALESCE(p.name,s.name),NULL,NULL
        FROM inventory_items s LEFT JOIN products p ON p.id=s.product_id WHERE s.deleted_at IS NULL
        AND (instr(lower(COALESCE(p.name,s.name)||' '||COALESCE(p.translated_name,s.translated_name,'')||' '||s.notes),lower(?1))>0
             OR ?1=CAST(s.on_hand AS TEXT))
        ORDER BY s.name LIMIT 12"),
    ("tables.manage", "tables", "SELECT id,label,NULL,NULL FROM cafe_tables
        WHERE instr(lower(label||' '||number),lower(?1))>0 ORDER BY number LIMIT 12"),
    ("pos.sell", "orders", "SELECT o.id,COALESCE(t.label,substr(o.id,1,8)),NULL,NULL FROM orders o
        LEFT JOIN cafe_tables t ON t.id=o.table_id WHERE o.status='open' AND
        (instr(lower(o.id||' '||COALESCE(t.label,'')||' '||COALESCE(o.note,'')),lower(?1))>0
        OR EXISTS(SELECT 1 FROM order_items l WHERE l.order_id=o.id AND
            instr(lower(l.pos_name||' '||COALESCE(l.pos_translated_name,'')),lower(?1))>0))
        ORDER BY o.opened_at DESC LIMIT 12"),
    ("invoices.read", "invoices", "SELECT CAST(i.number AS TEXT),'#'||i.number,i.business_date,NULL FROM invoices i
        WHERE i.number IS NOT NULL AND i.status<>'deleted' AND i.monthly_user_id IS NULL AND
        (instr(lower('#'||i.number||' '||i.business_date||' '||COALESCE(i.table_name,'')||' '||COALESCE(i.cashier_name,'')),lower(?1))>0
        OR ?1 IN (printf('%.2f',i.total_minor/100.0),CASE WHEN i.total_minor%100=0 THEN CAST(i.total_minor/100 AS TEXT) END)
        OR EXISTS(SELECT 1 FROM invoice_items l WHERE l.invoice_id=i.id AND
            instr(lower(l.name_snapshot||' '||COALESCE(l.translated_snapshot,'')),lower(?1))>0))
        ORDER BY i.number DESC LIMIT 12"),
    ("purchases.read", "purchases", "SELECT p.id,s.name||CASE WHEN p.reference='' THEN '' ELSE ' · '||p.reference END,p.business_date,NULL
        FROM purchases p JOIN suppliers s ON s.id=p.supplier_id WHERE p.method IS NOT NULL AND
        instr(lower(s.name||' '||p.reference||' '||p.notes||' '||p.business_date),lower(?1))>0
        ORDER BY p.business_date DESC,p.rowid DESC LIMIT 12"),
    ("expenses.read", "expenses", "SELECT e.id,e.description,e.business_date,NULL FROM expenses e
        WHERE e.method IS NOT NULL AND instr(lower(e.description||' '||e.notes||' '||e.business_date),lower(?1))>0
        ORDER BY e.business_date DESC,e.rowid DESC LIMIT 12"),
];

pub(super) fn find(tx: &Transaction<'_>, actor: &str, query: &str) -> Reply {
    let query = query.trim();
    if !valid_text(query, 100) {
        return Ok(Err(AuthError::InvalidFilter));
    }
    if query.is_empty() {
        return Ok(Ok(json!([])));
    }
    let permissions = permissions_for(tx, actor)?;
    let mut results = Vec::new();
    for (permission, group, sql) in GROUPS {
        if permissions.iter().any(|grant| grant == permission) {
            results.extend(read_rows(tx, sql, [query], |row| {
                Ok(json!({
                    "kind": row.get::<_, Option<String>>(3)?.as_deref().unwrap_or(group),
                    "id": row.get::<_, String>(0)?,
                    "name": row.get::<_, String>(1)?,
                    "date": row.get::<_, Option<String>>(2)?,
                }))
            })?);
        }
    }
    Ok(Ok(json!(results)))
}
