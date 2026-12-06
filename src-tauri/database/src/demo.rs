use crate::{
    auth::{verify_password, Auth, AuthError},
    catalog::{CatalogAction, ImageEdit},
    pos::{InvoiceAdminAction, Method, Order, PosAction, PosResponse},
    stock::{ProductType, StockConfig},
    tables::TableAction,
};
use rusqlite::{params, OptionalExtension};
use uuid::Uuid;

impl Auth {
    pub fn verify_demo_owner(&self, password: &str) -> Result<(), AuthError> {
        self.authorized(&["demo.manage"],|tx,actor| {
            let hash:Option<String>=tx.query_row(
                "SELECT password_hash FROM users WHERE id=?1 AND EXISTS(
                 SELECT 1 FROM user_roles ur JOIN roles r ON r.id=ur.role_id WHERE ur.user_id=?1 AND r.code='owner')",
                [actor],|r|r.get(0)).optional()?;
            let Some(hash)=hash else{return Ok(Err(AuthError::Forbidden));};
            Ok(if password.len()<=256 && verify_password(password,&hash) {Ok(())}else{Err(AuthError::InvalidCredentials)})
        })
    }
}

const MENU: &[(&str, [&str; 5], [&str; 5], ProductType)] = &[
    (
        "إسبريسو · Espresso",
        ["إسبريسو", "دبل إسبريسو", "أمريكانو", "ريستريتو", "لونغو"],
        [
            "Espresso",
            "Double espresso",
            "Americano",
            "Ristretto",
            "Lungo",
        ],
        ProductType::Regular,
    ),
    (
        "قهوة بالحليب · Milk coffee",
        ["كابتشينو", "لاتيه", "فلات وايت", "كورتادو", "موكا"],
        ["Cappuccino", "Latte", "Flat white", "Cortado", "Mocha"],
        ProductType::Regular,
    ),
    (
        "ساخن · Hot drinks",
        ["شاي أسود", "شاي نعناع", "ينسون", "كاكاو", "قرفة"],
        [
            "Black tea",
            "Mint tea",
            "Anise",
            "Hot cocoa",
            "Cinnamon tea",
        ],
        ProductType::Regular,
    ),
    (
        "بارد · Cold drinks",
        [
            "مياه معدنية",
            "بيبسي",
            "عصير مانجو",
            "صودا ليمون",
            "عصير جوافة",
        ],
        [
            "Mineral water",
            "Pepsi",
            "Mango juice",
            "Lemon soda",
            "Guava juice",
        ],
        ProductType::Stock,
    ),
    (
        "وجبات خفيفة · Snacks",
        ["بسكويت", "براونيز", "تمر", "كوكيز", "ويفر"],
        ["Biscuits", "Brownies", "Dates", "Cookies", "Wafers"],
        ProductType::Stock,
    ),
    (
        "بن · Coffee beans",
        ["تركي سادة", "تركي محوج", "برازيلي", "كولومبي", "خلطة البيت"],
        [
            "Plain Turkish",
            "Spiced Turkish",
            "Brazilian",
            "Colombian",
            "House blend",
        ],
        ProductType::Weight,
    ),
];

/// Populate a fresh isolated database initialized by the caller.
pub fn seed(auth: &Auth, password: &str) -> Result<(), AuthError> {
    auth.verify_demo_owner(password)?;
    if !auth
        .catalog_action(CatalogAction::Manage)?
        .products
        .is_empty()
    {
        return Ok(());
    }
    let mut products = Vec::new();
    for (group, (category, names, translations, kind)) in MENU.iter().enumerate() {
        let catalog = auth.catalog_action(CatalogAction::SaveCategory {
            id: None,
            name: (*category).into(),
            active: true,
        })?;
        let category_id = &catalog
            .categories
            .iter()
            .find(|c| c.name == *category)
            .ok_or(AuthError::InvalidCatalog)?
            .id;
        let variants = if group == 2 || group == 4 { 1 } else { 2 };
        for (index, (name, translation)) in names.iter().zip(translations).enumerate() {
            for variant in 0..variants {
                let name = if variant == 0 {
                    name.to_string()
                } else if group == 5 {
                    format!("{name} تحميص داكن")
                } else {
                    format!("{name} كبير")
                };
                let translated = if variant == 0 {
                    translation.to_string()
                } else if group == 5 {
                    format!("{translation} dark roast")
                } else {
                    format!("Large {translation}")
                };
                let price = if group == 5 {
                    65000 + index as i64 * 4500 + variant * 3500
                } else {
                    2500 + group as i64 * 350 + index as i64 * 500 + variant * 1000
                };
                let opening = match kind {
                    ProductType::Regular => 0,
                    ProductType::Stock if index == 3 => 3,
                    ProductType::Stock if index == 4 => 0,
                    ProductType::Stock => 400,
                    ProductType::Weight if index == 3 => 250,
                    ProductType::Weight if index == 4 => 0,
                    ProductType::Weight => 25_000,
                };
                let catalog = auth.catalog_action(CatalogAction::SaveProduct {
                    id: None,
                    name: name.clone(),
                    translated_name: Some(translated),
                    category_id: category_id.clone(),
                    price_minor: price,
                    cost_minor: Some(price / 3),
                    active: true,
                    image: ImageEdit::Keep,
                    stock: Some(StockConfig {
                        product_type: *kind,
                        opening,
                        minimum: if group == 5 { 500 } else { 5 },
                        measure_label: String::new(),
                    }),
                })?;
                let saved = catalog
                    .products
                    .into_iter()
                    .find(|p| p.name == name)
                    .ok_or(AuthError::InvalidCatalog)?;
                if index < 3 {
                    products.push((saved.id, group));
                }
            }
        }
    }
    let pick = |groups: &[usize], index: usize| {
        let matches: Vec<_> = products
            .iter()
            .filter(|(_, group)| groups.contains(group))
            .collect();
        matches[index % matches.len()].0.as_str()
    };
    let add = |order: &str,
               table: Option<String>,
               revision: i64,
               product: &str,
               quantity: i64|
     -> Result<Order, AuthError> {
        match auth.pos_action(PosAction::Line {
            id: order.into(),
            table_id: table,
            revision,
            product_id: product.into(),
            quantity,
        })? {
            PosResponse::Order(Some(order)) => Ok(order),
            _ => Err(AuthError::DatabaseUnavailable),
        }
    };
    for index in 0..50 {
        let order_id = Uuid::new_v4().to_string();
        let order = add(
            &order_id,
            None,
            0,
            pick(&[0, 1, 2], index),
            1 + (index % 2) as i64,
        )?;
        let order = match index % 3 {
            0 => add(&order_id, None, order.revision, pick(&[3, 4], index), 2)?,
            1 => add(&order_id, None, order.revision, pick(&[5], index), 250)?,
            _ => order,
        };
        let method = [Method::Cash, Method::Card, Method::Electronic][index % 3];
        auth.pos_action(PosAction::Checkout {
            id: order_id.clone(),
            revision: order.revision,
            method,
            received_minor: matches!(method, Method::Cash).then(|| order.totals.total_minor + 2000),
        })?;
        let age = format!("-{} days", (49 - index) * 29 / 49);
        auth.db.transaction(|tx|{
            tx.execute("UPDATE invoices SET issued_at=strftime('%Y-%m-%dT%H:%M:%fZ','now',?1),
                business_date=date('now','localtime',?1) WHERE order_id=?2",params![age,order_id])?;
            tx.execute("UPDATE orders SET opened_at=strftime('%Y-%m-%dT%H:%M:%fZ','now',?1) WHERE id=?2",params![age,order_id])?;
            tx.execute("UPDATE payments SET received_at=strftime('%Y-%m-%dT%H:%M:%fZ','now',?1)
                WHERE invoice_id=(SELECT id FROM invoices WHERE order_id=?2)",params![age,order_id])?;
            tx.execute("UPDATE inventory_transactions SET recorded_at=strftime('%Y-%m-%dT%H:%M:%fZ','now',?1)
                WHERE order_id=?2",params![age,order_id])?;
            Ok(())
        })?;
    }
    for (number, delete, restore_stock) in [
        (1, false, true),
        (2, false, false),
        (4, true, true),
        (5, true, false),
    ] {
        auth.invoice_admin(
            InvoiceAdminAction::Reverse {
                number,
                delete,
                restore_stock,
                reason: "Demo accounting adjustment".into(),
            },
            Some(password),
        )?;
    }
    let tables = auth.table_action(TableAction::Read)?;
    for index in 0..10 {
        let table = tables
            .get(index)
            .filter(|_| index < 3)
            .map(|table| table.id.clone());
        let id = Uuid::new_v4().to_string();
        let order = add(&id, table.clone(), 0, pick(&[3], index), 2)?;
        let order = add(&id, table, order.revision, pick(&[5], index), 125)?;
        if index >= 5 {
            auth.pos_action(PosAction::Cancel {
                id,
                revision: order.revision,
                reason: "Demo order cancellation".into(),
            })?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        stock::{StockAction, StockResponse},
        Database,
    };
    use std::sync::Arc;
    #[test]
    fn demo_is_idempotent_balanced_and_isolated_from_another_database() {
        let production = tempfile::tempdir().unwrap();
        let sandbox = tempfile::tempdir().unwrap();
        let auth = Auth::new(Arc::new(Database::new(production.path().to_owned())));
        let demo = Auth::new(Arc::new(Database::new(sandbox.path().to_owned())));
        let password = Uuid::new_v4().to_string();
        auth.setup("Production fixture", "owner", &password, &password)
            .unwrap();
        demo.setup("Demo fixture", "demo", &password, &password)
            .unwrap();
        seed(&demo, &password).unwrap();
        seed(&demo, &password).unwrap();
        assert_eq!(auth.net_sales().unwrap(), 0);
        assert!(auth
            .catalog_action(CatalogAction::Manage)
            .unwrap()
            .products
            .is_empty());
        assert_eq!(
            demo.catalog_action(CatalogAction::Manage)
                .unwrap()
                .products
                .len(),
            50
        );
        let StockResponse::Balances(rows) = demo.stock_action(StockAction::Read).unwrap() else {
            panic!("balances")
        };
        assert!(rows
            .iter()
            .all(|row| row.on_hand - row.reserved == row.available && row.available >= 0));
        assert!(rows.iter().any(|row| row.reserved > 0));
        let PosResponse::Orders(orders) = demo.pos_action(PosAction::OpenOrders).unwrap() else {
            panic!("open orders")
        };
        assert_eq!(orders.len(), 5);
        demo.db
            .transaction(|tx| {
                assert_eq!(
                    tx.query_row("SELECT COUNT(*) FROM invoices", [], |r| r.get::<_, i64>(0))?,
                    50
                );
                assert_eq!(
                    tx.query_row(
                        "SELECT COUNT(*) FROM orders WHERE status='cancelled'",
                        [],
                        |r| r.get::<_, i64>(0)
                    )?,
                    5
                );
                Ok(())
            })
            .unwrap();
        drop(demo);
        sandbox.close().unwrap();
        assert_eq!(auth.net_sales().unwrap(), 0);
    }
}
