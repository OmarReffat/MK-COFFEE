use super::*;
use crate::{
    catalog::{CatalogAction, ImageEdit},
    pos::{InvoiceAdminAction, Method, PosAction, PosResponse},
    stock::{ProductType, StockConfig},
    tables::TableAction,
    Database,
};
use std::sync::Arc;

fn request(auth: &Auth, value: Value) -> std::result::Result<Value, AuthError> {
    auth.shop_action(serde_json::from_value(value).unwrap())
}
fn finance(auth: &Auth, value: Value) -> std::result::Result<Value, AuthError> {
    request(auth, json!({"type":"finance","request":value}))
}
fn fixture() -> (tempfile::TempDir, Auth, String, String) {
    let directory = tempfile::tempdir().unwrap();
    let auth = Auth::new(Arc::new(Database::new(directory.path().to_owned())));
    let password = Uuid::new_v4().to_string();
    auth.setup("Fixture", "owner", &password, &password)
        .unwrap();
    let category = auth
        .catalog_action(CatalogAction::SaveCategory {
            id: None,
            name: "Fixture menu".into(),
            active: true,
        })
        .unwrap()
        .categories
        .remove(0)
        .id;
    (directory, auth, password, category)
}
fn item(auth: &Auth, name: &str, unit: &str, opening: i64) -> String {
    request(auth, json!({"type":"save_item","item":{"id":null,"name":name,"translated":"","unit":unit,
        "categoryId":"ingredients","notes":"","opening":opening,"minimum":1,"packageSize":1,"active":true,"optionalExtra":true}}))
        .unwrap()["items"].as_array().unwrap().iter().find(|row|row["name"]==name).unwrap()["id"].as_str().unwrap().into()
}
fn product(
    auth: &Auth,
    category: &str,
    name: &str,
    kind: ProductType,
    opening: i64,
    price: i64,
    cost: Option<i64>,
) -> String {
    auth.catalog_action(CatalogAction::SaveProduct {
        id: None,
        name: name.into(),
        translated_name: None,
        category_id: category.into(),
        price_minor: price,
        cost_minor: cost,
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
    .find(|row| row.name == name)
    .unwrap()
    .id
}
fn change_line(
    auth: &Auth,
    order: &str,
    table: Option<String>,
    revision: i64,
    product: &str,
    amount: i64,
) -> std::result::Result<i64, AuthError> {
    let PosResponse::Order(Some(order)) = auth.pos_action(PosAction::Line {
        id: order.into(),
        table_id: table,
        revision,
        product_id: product.into(),
        quantity: amount,
    })?
    else {
        panic!("expected order");
    };
    Ok(order.revision)
}
fn checkout(auth: &Auth, order: &str, revision: i64, method: Method) -> i64 {
    let PosResponse::Invoice(invoice) = auth
        .pos_action(PosAction::Checkout {
            id: order.into(),
            revision,
            method,
            received_minor: matches!(method, Method::Cash).then_some(150_000),
        })
        .unwrap()
    else {
        panic!("expected invoice");
    };
    invoice.summary.number
}
fn stock(auth: &Auth, name: &str) -> (i64, i64) {
    let state = request(auth, json!({"type":"inventory"})).unwrap();
    let row = state["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["name"] == name)
        .unwrap();
    (
        row["physical"].as_i64().unwrap(),
        row["reserved"].as_i64().unwrap(),
    )
}

#[test]
fn consumes_the_same_physical_stock_for_prepared_and_direct_sales() {
    let (_directory, auth, password, category) = fixture();
    let bags = item(&auth, "Tea bags", "tea_bag", 100);
    let sugar = item(&auth, "Sugar", "g", 1000);
    let cups = item(&auth, "Cups", "each", 50);
    let tea = product(&auth, &category, "Tea", ProductType::Regular, 0, 2000, None);
    let pepsi = product(
        &auth,
        &category,
        "Pepsi",
        ProductType::Stock,
        24,
        2500,
        None,
    );
    let water = product(
        &auth,
        &category,
        "Water",
        ProductType::Stock,
        12,
        1000,
        None,
    );
    let beans = product(
        &auth,
        &category,
        "Beans",
        ProductType::Weight,
        1000,
        80000,
        None,
    );
    let beans_id = request(&auth, json!({"type":"inventory"})).unwrap()["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["productId"] == beans)
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let coffee = product(
        &auth,
        &category,
        "Coffee",
        ProductType::Regular,
        0,
        2500,
        None,
    );
    request(&auth,json!({"type":"save_ingredients","productId":coffee,"lines":[{"itemId":beans_id,"quantity":8,"condition":"always"}]})).unwrap();
    request(&auth,json!({"type":"save_ingredients","productId":tea,"lines":[
        {"itemId":bags,"quantity":1,"condition":"always"},{"itemId":sugar,"quantity":10,"condition":"always"},
        {"itemId":cups,"quantity":1,"condition":"takeaway"}]})).unwrap();
    let table = auth.table_action(TableAction::Read).unwrap().remove(0).id;
    let dine = Uuid::new_v4().to_string();
    let takeaway = Uuid::new_v4().to_string();
    let dine_revision = change_line(&auth, &dine, Some(table.clone()), 0, &tea, 2).unwrap();
    let mut revision = change_line(&auth, &takeaway, None, 0, &tea, 3).unwrap();
    for (product, amount) in [(&pepsi, 2), (&water, 1), (&beans, 250)] {
        revision = change_line(&auth, &takeaway, None, revision, product, amount).unwrap();
    }
    assert_eq!(stock(&auth, "Tea bags"), (100, 5));
    assert_eq!(stock(&auth, "Sugar"), (1000, 50));
    assert_eq!(stock(&auth, "Cups"), (50, 3));
    // Product edits do not change the already accepted order lines.
    request(
        &auth,
        json!({"type":"save_ingredients","productId":tea,"lines":[]}),
    )
    .unwrap();
    checkout(&auth, &dine, dine_revision, Method::Cash);
    let number = checkout(&auth, &takeaway, revision, Method::Cash);
    for (name, expected) in [
        ("Tea bags", 95),
        ("Sugar", 950),
        ("Cups", 47),
        ("Pepsi", 22),
        ("Water", 11),
        ("Beans", 750),
    ] {
        assert_eq!(stock(&auth, name), (expected, 0), "{name}");
    }
    let coffee_order = Uuid::new_v4().to_string();
    let revision = change_line(&auth, &coffee_order, Some(table.clone()), 0, &coffee, 1).unwrap();
    assert_eq!(stock(&auth, "Beans"), (750, 8));
    checkout(&auth, &coffee_order, revision, Method::Card);
    assert_eq!(stock(&auth, "Beans"), (742, 0));

    for _ in 0..2 {
        auth.invoice_admin(
            InvoiceAdminAction::ReverseDirect {
                number,
                delete: false,
                reason: "Direct only".into(),
            },
            Some(&password),
        )
        .unwrap();
    }
    assert_eq!(stock(&auth, "Cups"), (47, 0));
    assert_eq!(stock(&auth, "Pepsi"), (24, 0));
    auth.invoice_admin(
        InvoiceAdminAction::Reverse {
            number,
            delete: true,
            reason: "Archive".into(),
            restore_stock: true,
        },
        Some(&password),
    )
    .unwrap();
    assert_eq!(stock(&auth, "Cups"), (50, 0));
    assert_eq!(stock(&auth, "Pepsi"), (24, 0));
    assert_eq!(stock(&auth, "Beans"), (992, 0));

    request(&auth,json!({"type":"save_ingredients","productId":tea,"lines":[{"itemId":cups,"quantity":1,"condition":"takeaway"}]})).unwrap();
    request(&auth,json!({"type":"adjust","id":cups,"operation":Uuid::new_v4().to_string(),"kind":"count","quantity":0,"reason":"Count"})).unwrap();
    let order = Uuid::new_v4().to_string();
    assert!(matches!(
        change_line(&auth, &order, None, 0, &tea, 1),
        Err(AuthError::InsufficientStock)
    ));
    let revision = change_line(&auth, &order, Some(table), 0, &tea, 1).unwrap();
    assert!(matches!(
        auth.pos_action(PosAction::Fulfillment {
            id: order,
            revision,
            table_id: None
        }),
        Err(AuthError::InsufficientStock)
    ));
}

#[test]
fn profit_and_cash_use_separate_amounts_and_purchases_are_idempotent() {
    let (_directory, auth, _password, category) = fixture();
    let cups = item(&auth, "Cups", "each", 0);
    let date = auth
        .db
        .transaction(|tx| {
            Ok(tx.query_row("SELECT date('now','localtime')", [], |r| {
                r.get::<_, String>(0)
            })?)
        })
        .unwrap();
    let purchase_id = Uuid::new_v4().to_string();
    let purchase = json!({"type":"purchase","id":purchase_id,"date":date,"supplier":"Fixture","reference":"","method":"cash","notes":"",
        "lines":[{"itemId":cups,"quantity":5,"unit":"pack","packageSize":50,"total":40_000}]});
    finance(&auth, purchase.clone()).unwrap();
    finance(&auth, purchase).unwrap();
    assert_eq!(stock(&auth, "Cups"), (250, 0));
    let invalid = json!({"type":"purchase","id":Uuid::new_v4().to_string(),"date":date,"supplier":"","reference":"","method":"cash","notes":"",
        "lines":[{"itemId":cups,"quantity":1,"unit":"each","packageSize":1,"total":1},{"itemId":"missing","quantity":1,"unit":"each","packageSize":1,"total":1}]});
    assert!(finance(&auth, invalid).is_err());
    assert_eq!(stock(&auth, "Cups"), (250, 0));
    let categories = finance(
        &auth,
        json!({"type":"expenses","from":date,"to":date,"search":"","category":""}),
    )
    .unwrap();
    let category_id = categories["categories"][0]["id"].as_str().unwrap();
    finance(
        &auth,
        json!({"type":"expense","id":Uuid::new_v4().to_string(),"date":date,"category":category_id,
        "method":"cash","amount":10_000,"description":"Fixture expense","notes":""}),
    )
    .unwrap();
    let drink = product(
        &auth,
        &category,
        "Fixture drink",
        ProductType::Regular,
        0,
        100_000,
        Some(30_000),
    );
    let order = Uuid::new_v4().to_string();
    let revision = change_line(&auth, &order, None, 0, &drink, 1).unwrap();
    checkout(&auth, &order, revision, Method::Cash);
    let report = || finance(&auth, json!({"type":"dashboard","from":date,"to":date})).unwrap();
    let totals = report();
    for (key, value) in [
        ("sales", 100000),
        ("knownCogs", 30000),
        ("grossProfit", 70000),
        ("netProfit", 60000),
        ("purchases", 40000),
        ("expenses", 10000),
    ] {
        assert_eq!(totals[key], value, "{key}");
    }
    assert_eq!(totals["cash"]["net"], 50_000);
    for method in [Method::Card, Method::Electronic] {
        let order = Uuid::new_v4().to_string();
        let revision = change_line(&auth, &order, None, 0, &drink, 1).unwrap();
        checkout(&auth, &order, revision, method);
    }
    assert_eq!(report()["cash"]["net"], 50_000);
    let test_carton = finance(
        &auth,
        json!({"type":"purchase","id":Uuid::new_v4().to_string(),"date":date,"supplier":"","reference":"","method":"card","notes":"",
        "lines":[{"itemId":cups,"quantity":3,"unit":"carton","packageSize":24,"total":7200}]}),
    );
    assert!(test_carton.is_ok());
    assert_eq!(stock(&auth, "Cups"), (322, 0));
}

#[test]
fn till_closing_carries_count_and_keeps_cash_refunds_separate() {
    let (_directory, auth, password, category) = fixture();
    let (date, next) = auth
        .db
        .transaction(|tx| {
            Ok(tx.query_row(
                "SELECT date('now','localtime'),date('now','localtime','+1 day')",
                [],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
            )?)
        })
        .unwrap();
    let movement = |day: &str, kind: &str, amount: i64, number: Option<i64>| {
        finance(
            &auth,
            json!({
                "type":"cash","id":Uuid::new_v4().to_string(),"date":day,"kind":kind,"amount":amount,"invoice":number,"reason":"Fixture cash",
            }),
        )
    };
    let report = |from: &str, to: &str| {
        finance(&auth, json!({"type":"dashboard","from":from,"to":to})).unwrap()
    };
    movement(&date, "opening", 10000, None).unwrap();
    let product = product(
        &auth,
        &category,
        "Cash sale",
        ProductType::Regular,
        0,
        5000,
        Some(1000),
    );
    let order = Uuid::new_v4().to_string();
    let revision = change_line(&auth, &order, None, 0, &product, 1).unwrap();
    let number = checkout(&auth, &order, revision, Method::Cash);
    auth.invoice_admin(
        InvoiceAdminAction::Reverse {
            number,
            delete: false,
            reason: "Accounting fixture".into(),
            restore_stock: false,
        },
        Some(&password),
    )
    .unwrap();
    assert_eq!(report(&date, &date)["cash"]["expected"], 15000);
    movement(&date, "closing", 14000, None).unwrap();
    assert_eq!(report(&date, &date)["cash"]["difference"], -1000);
    assert_eq!(report(&next, &next)["cash"]["opening"], 14000);
    movement(&next, "refund", 0, Some(number)).unwrap();
    assert!(movement(&next, "refund", 0, Some(number)).is_err());
    assert_eq!(report(&next, &next)["cash"]["expected"], 9000);
    assert_eq!(report(&date, &next)["cash"]["expected"], 9000);
}

#[test]
fn linked_stock_keeps_one_balance_through_sale_and_reversal() {
    let (_directory, auth, password, category) = fixture();
    let cans = item(&auth, "Pepsi storage", "can", 48);
    let linked = |name: &str, weighed| {
        auth.catalog_action(CatalogAction::SaveLinkedProduct {
            item_id: cans.clone(),
            weighed,
            product: Box::new(CatalogAction::SaveProduct {
                id: None,
                name: name.into(),
                translated_name: None,
                category_id: category.clone(),
                price_minor: 2500,
                cost_minor: None,
                active: true,
                image: ImageEdit::Keep,
                stock: None,
            }),
        })
    };
    assert!(matches!(
        linked("Incompatible", true),
        Err(AuthError::InvalidStock)
    ));
    let result = linked("Pepsi", false).unwrap();
    assert_eq!(result.products.len(), 1);
    let product = &result.products[0];
    assert_eq!(product.stock.as_ref().unwrap().item_id, cans);
    assert_eq!(stock(&auth, "Pepsi storage"), (48, 0));
    assert_eq!(
        request(&auth, json!({"type":"inventory"})).unwrap()["items"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let order = Uuid::new_v4().to_string();
    let revision = change_line(&auth, &order, None, 0, &product.id, 1).unwrap();
    assert_eq!(stock(&auth, "Pepsi storage"), (48, 1));
    let number = checkout(&auth, &order, revision, Method::Cash);
    assert_eq!(stock(&auth, "Pepsi storage"), (47, 0));
    for _ in 0..2 {
        auth.invoice_admin(
            InvoiceAdminAction::Reverse {
                number,
                delete: false,
                reason: "Fixture".into(),
                restore_stock: true,
            },
            Some(&password),
        )
        .unwrap();
    }
    assert_eq!(stock(&auth, "Pepsi storage"), (48, 0));
}

#[test]
fn monthly_charges_snapshot_cost_and_cash_is_settlement_only() {
    let (_directory, auth, _password, category) = fixture();
    let user = auth
        .db
        .transaction(|tx| {
            Ok(tx.query_row("SELECT id FROM users LIMIT 1", [], |r| {
                r.get::<_, String>(0)
            })?)
        })
        .unwrap();
    let today = auth
        .db
        .transaction(|tx| {
            Ok(tx.query_row("SELECT date('now','localtime')", [], |r| {
                r.get::<_, String>(0)
            })?)
        })
        .unwrap();
    let monthly = |command: Value| request(&auth, json!({"type":"monthly","request":command}));
    monthly(json!({"type":"enable","userId":user,"enabled":true,"canCharge":false})).unwrap();
    let pepsi = item(&auth, "Pepsi", "can", 48);
    finance(&auth,json!({"type":"purchase","id":Uuid::new_v4().to_string(),"date":today,"supplier":"","reference":"","method":"card","notes":"",
        "lines":[{"itemId":pepsi,"quantity":1,"unit":"each","packageSize":1,"total":1700}]})).unwrap();
    // Opening inventory has no estimated cost until the owner values it.
    auth.db
        .transaction(|tx| {
            tx.execute(
                "UPDATE inventory_items SET average_cost_micro=1700000000 WHERE id=?1",
                [&pepsi],
            )?;
            Ok(())
        })
        .unwrap();
    let tracked = auth
        .catalog_action(CatalogAction::SaveLinkedProduct {
            item_id: pepsi.clone(),
            weighed: false,
            product: Box::new(CatalogAction::SaveProduct {
                id: None,
                name: "Pepsi POS".into(),
                translated_name: None,
                category_id: category.clone(),
                price_minor: 2500,
                cost_minor: None,
                active: true,
                image: ImageEdit::Keep,
                stock: None,
            }),
        })
        .unwrap()
        .products
        .remove(0)
        .id;
    let tea = product(
        &auth,
        &category,
        "Tea",
        ProductType::Regular,
        0,
        1000,
        Some(300),
    );
    let coffee = product(
        &auth,
        &category,
        "Coffee",
        ProductType::Regular,
        0,
        2500,
        Some(800),
    );
    let order = Uuid::new_v4().to_string();
    let rev = change_line(&auth, &order, None, 0, &tea, 20).unwrap();
    let rev = change_line(&auth, &order, None, rev, &coffee, 15).unwrap();
    let rev = change_line(&auth, &order, None, rev, &tracked, 10).unwrap();
    let PosResponse::MonthlyQuote(quote) = auth
        .pos_action(PosAction::MonthlyQuote {
            id: order.clone(),
            revision: rev,
        })
        .unwrap()
    else {
        panic!()
    };
    assert_eq!(quote, 35000);
    let PosResponse::Invoice(receipt) = auth
        .pos_action(PosAction::MonthlyCheckout {
            id: order,
            revision: rev,
            user_id: user.clone(),
        })
        .unwrap()
    else {
        panic!()
    };
    assert_eq!(receipt.summary.total_minor, 35000);
    assert_eq!(receipt.summary.method, "monthly");
    assert_eq!(stock(&auth, "Pepsi"), (39, 0));
    let summary = || finance(&auth, json!({"type":"dashboard","from":today,"to":today})).unwrap();
    assert_eq!(summary()["cash"]["net"], 0);
    assert_eq!(auth.net_sales().unwrap(), 0);
    let id = Uuid::new_v4().to_string();
    for _ in 0..2 {
        monthly(json!({"type":"settle","id":id,"userId":user,"amount":10000,"method":"cash"}))
            .unwrap();
    }
    assert_eq!(summary()["cash"]["net"], 10000);
    let statement = monthly(json!({"type":"statement","userId":user,"month":&today[..7]})).unwrap();
    assert_eq!(statement["consumption"], 35000);
    assert_eq!(statement["payments"], 10000);
    assert_eq!(statement["outstanding"], 25000);
    finance(&auth,json!({"type":"purchase","id":Uuid::new_v4().to_string(),"date":today,"supplier":"","reference":"","method":"card","notes":"",
        "lines":[{"itemId":pepsi,"quantity":10,"unit":"each","packageSize":1,"total":29000}]})).unwrap();
    let recalculated =
        monthly(json!({"type":"statement","userId":user,"month":&today[..7]})).unwrap();
    assert_eq!(recalculated["consumption"], 35000);
    let next: String = auth
        .db
        .transaction(|tx| {
            Ok(tx.query_row(
                "SELECT strftime('%Y-%m','now','localtime','start of month','+1 month')",
                [],
                |r| r.get(0),
            )?)
        })
        .unwrap();
    let carry = monthly(json!({"type":"statement","userId":user,"month":next})).unwrap();
    assert_eq!(carry["opening"], 25000);
    assert_eq!(carry["consumption"], 0);
    assert_eq!(carry["outstanding"], 25000);
    let uncosted = product(
        &auth,
        &category,
        "No cost",
        ProductType::Regular,
        0,
        1000,
        None,
    );
    let order = Uuid::new_v4().to_string();
    let revision = change_line(&auth, &order, None, 0, &uncosted, 1).unwrap();
    assert!(matches!(
        auth.pos_action(PosAction::MonthlyCheckout {
            id: order,
            revision,
            user_id: user
        }),
        Err(AuthError::MissingCost)
    ));
    assert_eq!(auth.net_sales().unwrap(), 0);
}

#[test]
fn archive_requires_reauthentication_and_keeps_historical_invoice() {
    let (_directory, auth, password, category) = fixture();
    let p = product(
        &auth,
        &category,
        "Historical",
        ProductType::Regular,
        0,
        2500,
        Some(1000),
    );
    let empty = product(
        &auth,
        &category,
        "Unused",
        ProductType::Regular,
        0,
        900,
        None,
    );
    let delete = |id: &str, secret: &str| {
        request(
            &auth,
            json!({"type":"archive","request":{
                "type":"delete","id":id,"inventory":false,"reason":"Test reason","password":secret
            }}),
        )
    };
    assert!(matches!(
        delete(&empty, "incorrect"),
        Err(AuthError::InvalidCredentials)
    ));
    delete(&empty, &password).unwrap();
    let order = Uuid::new_v4().to_string();
    let revision = change_line(&auth, &order, None, 0, &p, 1).unwrap();
    assert!(matches!(
        delete(&p, &password),
        Err(AuthError::CatalogInUse)
    ));
    checkout(&auth, &order, revision, Method::Cash);
    delete(&p, &password).unwrap();
    assert!(auth
        .catalog_action(CatalogAction::Manage)
        .unwrap()
        .products
        .is_empty());
    assert_eq!(auth.net_sales().unwrap(), 2500);
    request(
        &auth,
        json!({"type":"archive","request":{"type":"restore","id":p}}),
    )
    .unwrap();
    assert_eq!(
        auth.catalog_action(CatalogAction::Manage)
            .unwrap()
            .products
            .len(),
        1
    );
}

#[test]
fn priced_invoice_extras_enforce_ten_units_and_restore_stock_once() {
    let (_directory, auth, password, category) = fixture();
    let first = item(&auth, "Extra biscuits", "each", 20);
    let second = item(&auth, "Extra water", "bottle", 20);
    let measured = item(&auth, "Measured syrup", "ml", 20);
    auth.db
        .transaction(|tx| {
            tx.execute(
                "UPDATE inventory_items SET extra_price_minor=200 WHERE id=?1 OR id=?2",
                params![first, second],
            )?;
            Ok(())
        })
        .unwrap();
    let drink = product(
        &auth,
        &category,
        "Searchable tea",
        ProductType::Regular,
        0,
        1000,
        Some(300),
    );
    let order = Uuid::new_v4().to_string();
    let revision = change_line(&auth, &order, None, 0, &drink, 1).unwrap();
    let add = |item_id: &str, quantity, revision| {
        auth.pos_action(PosAction::Extra {
            id: order.clone(),
            item_id: item_id.into(),
            quantity,
            revision,
        })
    };
    assert!(matches!(
        add(&measured, 1, revision),
        Err(AuthError::InvalidStock)
    ));
    let PosResponse::Order(Some(first_saved)) = add(&first, 6, revision).unwrap() else {
        panic!()
    };
    assert!(matches!(
        add(&second, 5, first_saved.revision),
        Err(AuthError::ExtraLimit)
    ));
    assert_eq!(stock(&auth, "Extra water"), (20, 0));
    let PosResponse::Order(Some(full)) = add(&second, 4, first_saved.revision).unwrap() else {
        panic!()
    };
    assert_eq!(full.totals.total_minor, 3000);
    assert_eq!(stock(&auth, "Extra biscuits"), (20, 6));
    let number = checkout(&auth, &order, full.revision, Method::Card);
    assert_eq!(checkout(&auth, &order, full.revision, Method::Card), number);
    let PosResponse::Invoice(receipt) = auth.pos_action(PosAction::Invoice { number }).unwrap()
    else {
        panic!()
    };
    assert_eq!(receipt.lines.len(), 3);
    assert_eq!(receipt.lines[1].total_minor, 1200);
    assert_eq!(receipt.summary.total_minor, 3000);
    assert_eq!(stock(&auth, "Extra biscuits"), (14, 0));
    assert_eq!(stock(&auth, "Extra water"), (16, 0));
    let search = request(&auth, json!({"type":"search","query":"biscuits"})).unwrap();
    let expected_number = number.to_string();
    assert!(search
        .as_array()
        .unwrap()
        .iter()
        .any(|hit| hit["kind"] == "invoices" && hit["id"] == expected_number.as_str()));
    for _ in 0..2 {
        auth.invoice_admin(
            InvoiceAdminAction::Reverse {
                number,
                delete: false,
                reason: "Fixture".into(),
                restore_stock: true,
            },
            Some(&password),
        )
        .unwrap();
    }
    assert_eq!(stock(&auth, "Extra biscuits"), (20, 0));
    assert_eq!(stock(&auth, "Extra water"), (20, 0));
}

#[test]
fn waste_requires_inventory_adjust_and_reason_and_cannot_consume_reserved_units() {
    let (_directory, auth, password, category) = fixture();
    let id = item(&auth, "Waste sample", "each", 10);
    let drink = product(
        &auth,
        &category,
        "Regular tea",
        ProductType::Regular,
        0,
        1000,
        None,
    );
    let order = Uuid::new_v4().to_string();
    let revision = change_line(&auth, &order, None, 0, &drink, 1).unwrap();
    auth.pos_action(PosAction::Extra {
        id: order,
        item_id: id.clone(),
        quantity: 6,
        revision,
    })
    .unwrap();
    let operation = Uuid::new_v4().to_string();
    let waste = |operation: &str, reason: &str, quantity| {
        request(
            &auth,
            json!({
                "type":"adjust","kind":"waste","id":id,"operation":operation,"reason":reason,"quantity":quantity,
            }),
        )
    };
    assert!(matches!(
        waste(&operation, " ", 1),
        Err(AuthError::InvalidStock)
    ));
    assert!(matches!(
        waste(&operation, "Expired goods", 5),
        Err(AuthError::InvalidStock)
    ));
    for (username, role, display_name) in [
        ("manager", "manager", "Sample manager"),
        ("clerk", "inventory_clerk", "Sample clerk"),
        ("cashier", "cashier", "Sample cashier"),
    ] {
        auth.save_user(crate::auth::UserEdit {
            id: None,
            username,
            display_name,
            roles: &[role.into()],
            active: true,
            password: Some(&password),
        })
        .unwrap();
    }
    auth.logout().unwrap();
    auth.login("cashier", &password).unwrap();
    assert!(matches!(
        waste(&operation, "Expired goods", 2),
        Err(AuthError::Forbidden)
    ));
    auth.logout().unwrap();
    auth.login("manager", &password).unwrap();
    waste(&operation, "Expired goods", 2).unwrap();
    waste(&operation, "Expired goods", 2).unwrap();
    assert_eq!(stock(&auth, "Waste sample"), (8, 6));
    let moves = request(&auth, json!({"type":"movements","id":id})).unwrap();
    assert_eq!(moves[0]["kind"], "waste");
    assert_eq!(moves[0]["reason"], "Expired goods");
    assert_eq!(moves[0]["actor"], "Sample manager");
    auth.logout().unwrap();
    auth.login("clerk", &password).unwrap();
    waste(&Uuid::new_v4().to_string(), "Spilled", 1).unwrap();
    assert_eq!(stock(&auth, "Waste sample"), (7, 6));
    let moves = request(&auth, json!({"type":"movements","id":id})).unwrap();
    assert_eq!(moves[0]["actor"], "Sample clerk");
    auth.logout().unwrap();
    auth.login("owner", &password).unwrap();
    waste(&Uuid::new_v4().to_string(), "Owner waste", 1).unwrap();
    assert!(matches!(
        waste(&Uuid::new_v4().to_string(), "Excess", 1),
        Err(AuthError::InvalidStock)
    ));
    assert_eq!(stock(&auth, "Waste sample"), (6, 6));
}
