use base64::{engine::general_purpose::STANDARD, Engine};
use mk_coffee_database::{
    auth::{Auth, Status},
    catalog::{CatalogAction, ImageEdit},
    pos::{InvoiceAdminAction, Method, PosAction, PosResponse},
    stock::{ProductType, StockAction, StockConfig, StockResponse},
    tables::TableAction,
    Database,
};
use std::{
    env,
    fs::{File, OpenOptions},
    io::{self, Cursor},
    path::PathBuf,
    sync::Arc,
    time::Instant,
};
use uuid::Uuid;

const INVOICE_ID: &str = "00000000-0000-4000-8000-000000000001";
const ITEM_ID: &str = "00000000-0000-4000-8000-000000000002";

fn picture() -> String {
    let mut bytes = Cursor::new(Vec::new());
    image::DynamicImage::new_rgb8(5, 5)
        .write_to(&mut bytes, image::ImageFormat::Png)
        .unwrap();
    format!(
        "data:image/png;base64,{}",
        STANDARD.encode(bytes.into_inner())
    )
}

fn seed_sales(auth: &Auth, table_id: String, name: &str, password: &str) {
    let category = auth
        .catalog_action(CatalogAction::SaveCategory {
            id: None,
            name: "Synthetic drinks".into(),
            active: true,
        })
        .unwrap()
        .categories
        .remove(0);
    let product = auth
        .catalog_action(CatalogAction::SaveProduct {
            id: None,
            name: name.into(),
            translated_name: None,
            category_id: category.id.clone(),
            price_minor: 5000,
            cost_minor: Some(2500),
            active: true,
            image: ImageEdit::Replace { data: picture() },
            stock: None,
        })
        .unwrap()
        .products
        .remove(0);
    let paid_id = Uuid::new_v4().to_string();
    let PosResponse::Order(Some(order)) = auth
        .pos_action(PosAction::Line {
            id: paid_id.clone(),
            table_id: None,
            revision: 0,
            product_id: product.id.clone(),
            quantity: 2,
        })
        .unwrap()
    else {
        panic!("takeaway order")
    };
    auth.pos_action(PosAction::Checkout {
        id: paid_id,
        revision: order.revision,
        method: Method::Cash,
        received_minor: Some(12000),
    })
    .unwrap();
    let beans = auth
        .catalog_action(CatalogAction::SaveProduct {
            id: None,
            name: "ZZ fixture beans".into(),
            translated_name: None,
            category_id: category.id,
            price_minor: 80000,
            cost_minor: Some(30000),
            active: true,
            image: ImageEdit::Replace { data: picture() },
            stock: Some(StockConfig {
                product_type: ProductType::Weight,
                opening: 2000,
                minimum: 250,
                measure_label: String::new(),
            }),
        })
        .unwrap()
        .products
        .into_iter()
        .find(|p| p.name == "ZZ fixture beans")
        .unwrap();
    let reversed = Uuid::new_v4().to_string();
    auth.pos_action(PosAction::Line {
        id: reversed.clone(),
        table_id: None,
        revision: 0,
        product_id: beans.id.clone(),
        quantity: 125,
    })
    .unwrap();
    auth.pos_action(PosAction::Checkout {
        id: reversed,
        revision: 1,
        method: Method::Electronic,
        received_minor: None,
    })
    .unwrap();
    auth.invoice_admin(
        InvoiceAdminAction::Reverse {
            number: 2,
            delete: false,
            reason: "Synthetic cancellation".into(),
            restore_stock: false,
        },
        Some(password),
    )
    .unwrap();
    auth.invoice_admin(
        InvoiceAdminAction::Reverse {
            number: 2,
            delete: true,
            reason: "Synthetic deletion".into(),
            restore_stock: true,
        },
        Some(password),
    )
    .unwrap();
    let open = Uuid::new_v4().to_string();
    auth.pos_action(PosAction::Line {
        id: open.clone(),
        table_id: Some(table_id.clone()),
        revision: 0,
        product_id: product.id,
        quantity: 3,
    })
    .unwrap();
    auth.pos_action(PosAction::Line {
        id: open,
        table_id: Some(table_id),
        revision: 1,
        product_id: beans.id,
        quantity: 250,
    })
    .unwrap();
}

fn seed_shop(auth: &Auth) {
    use serde_json::json;
    let result=auth.shop_action(serde_json::from_value(json!({"type":"save_item","item":{
        "id":null,"name":"Cross-platform tea bags","translated":"","unit":"tea_bag","categoryId":"ingredients",
        "notes":"","opening":0,"minimum":10,"packageSize":100,"active":true}})).unwrap()).unwrap();
    let item = result["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["name"] == "Cross-platform tea bags")
        .unwrap();
    auth.shop_action(serde_json::from_value(json!({"type":"finance","request":{
        "type":"purchase","id":Uuid::new_v4().to_string(),"date":"2026-12-05","supplier":"Synthetic supplier",
        "reference":"PORTABLE","method":"cash","notes":"","lines":[{
            "itemId":item["id"],"quantity":3,"unit":"box","packageSize":100,"total":60000
        }]}})).unwrap()).unwrap();
}

fn verify_shop(auth: &Auth) {
    use serde_json::json;
    let list = auth
        .shop_action(serde_json::from_value(json!({"type":"inventory"})).unwrap())
        .unwrap();
    let item = list["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["name"] == "Cross-platform tea bags")
        .unwrap();
    assert_eq!(item["physical"], 300);
    assert_eq!(item["averageCostMicro"], 200000000);
    let ledger = auth
        .shop_action(
            serde_json::from_value(json!({"type":"finance","request":{
        "type":"purchases","from":"2026-12-05","to":"2026-12-05","search":"PORTABLE"}}))
            .unwrap(),
        )
        .unwrap();
    assert_eq!(ledger["total"], 60000);
    assert_eq!(ledger["rows"][0]["lines"][0]["quantity"], 300);
}

fn main() {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let [operation, origin, directory, archive] = args.as_slice() else {
        panic!("usage: portability_fixture create|verify windows|android DATA_DIR BACKUP");
    };
    let origin = origin.to_str().expect("synthetic origin");
    assert!(matches!(origin, "windows" | "android"));
    let directory = PathBuf::from(directory);
    assert!(!directory.exists(), "Use a new synthetic fixture directory");
    let db = Arc::new(Database::new(directory));
    let auth = Auth::new(db.clone());
    let data = format!("Synthetic fixture from {origin}");
    let credential = Uuid::new_v5(&Uuid::NAMESPACE_OID, data.as_bytes()).to_string();
    let start = Instant::now();
    match operation.to_str() {
        Some("create") => {
            assert!(matches!(
                auth.setup(&data, "fixture", &credential, &credential)
                    .unwrap(),
                Status::Authenticated { .. }
            ));
            println!(
                "Synthetic Argon2id owner setup: {} ms",
                start.elapsed().as_millis()
            );
            db.transaction(|tx| {
                tx.execute(
                    "INSERT INTO invoices (id, business_date, issued_at, currency, total_minor)
                     VALUES (?1, '2026-12-05', '2026-12-05T00:00:00Z', 'EGP', 2550)", [INVOICE_ID],
                )?;
                tx.execute(
                    "INSERT INTO invoice_items (id, invoice_id, name_snapshot, quantity_microunits, unit_price_minor, total_minor, historical_cost_minor)
                     VALUES (?1, ?2, ?3, 250000, 10200, 2550, 425)", [ITEM_ID, INVOICE_ID, &data],
                )?;
                Ok(())
            }).unwrap();
            let tables = auth
                .table_action(TableAction::Save {
                    id: None,
                    number: 9,
                    name: data.clone(),
                })
                .unwrap();
            let table_id = tables.last().unwrap().id.clone();
            auth.table_action(TableAction::SetService {
                id: table_id,
                out_of_service: true,
            })
            .unwrap();
            seed_sales(&auth, tables[0].id.clone(), &data, &credential);
            seed_shop(&auth);
            let manifest = auth
                .export_backup(|source| {
                    let mut destination = OpenOptions::new()
                        .create_new(true)
                        .write(true)
                        .open(archive)?;
                    io::copy(source, &mut destination)?;
                    destination.sync_all()
                })
                .unwrap();
            println!(
                "Created synthetic schema {} fixture with SQLite {}",
                manifest.schema_version,
                db.sqlite_version().unwrap()
            );
        }
        Some("verify") => {
            let mut file = File::open(archive).expect("existing synthetic fixture");
            let (backup, actor) = auth.prepare_restore(&mut file).unwrap();
            assert!(actor.is_none());
            auth.restore(backup, None).unwrap();
            assert_eq!(auth.status(false), Ok(Status::Locked));

            // Create a new database and auth service to verify the promoted file and its records
            // survive closing all application connections.
            let directory = PathBuf::from(&args[2]);
            drop(auth);
            drop(db);
            let db = Arc::new(Database::new(directory));
            let auth = Auth::new(db.clone());
            let start = Instant::now();
            let Status::Authenticated { user, .. } = auth.login("fixture", &credential).unwrap()
            else {
                panic!("expected restored account");
            };
            println!(
                "Synthetic Argon2id verification: {} ms",
                start.elapsed().as_millis()
            );
            assert_eq!(user.display_name, data);
            let tables = auth.table_action(TableAction::Read).unwrap();
            assert_eq!(tables.len(), 9);
            let table = tables.last().unwrap();
            assert_eq!(table.number, 9);
            assert_eq!(table.name, data);
            assert!(table.active && table.out_of_service);
            assert_eq!(tables[0].order_total_minor, Some(35000));
            assert_eq!(
                auth.catalog_action(CatalogAction::Read).unwrap().products[0].image,
                Some(picture())
            );
            let PosResponse::Invoice(invoice) =
                auth.pos_action(PosAction::Invoice { number: 1 }).unwrap()
            else {
                panic!("restored invoice")
            };
            assert_eq!(invoice.lines[0].name, data);
            assert_eq!(invoice.summary.total_minor, 10000);
            assert_eq!(invoice.change_minor, Some(2000));
            let PosResponse::Order(Some(open)) = auth
                .pos_action(PosAction::View {
                    table_id: Some(tables[0].id.clone()),
                    order_id: None,
                })
                .unwrap()
            else {
                panic!("restored open table order")
            };
            let PosResponse::Invoice(second) = auth
                .pos_action(PosAction::Checkout {
                    id: open.id,
                    revision: open.revision,
                    method: Method::Card,
                    received_minor: None,
                })
                .unwrap()
            else {
                panic!("next invoice")
            };
            assert_eq!(second.summary.number, 3);
            let StockResponse::Balances(balances) = auth.stock_action(StockAction::Read).unwrap()
            else {
                panic!("inventory")
            };
            assert_eq!(
                (
                    balances[0].on_hand,
                    balances[0].reserved,
                    balances[0].available
                ),
                (1750, 0, 1750)
            );
            assert!(auth
                .invoice_admin(InvoiceAdminAction::DeletedInvoice { number: 2 }, None)
                .is_ok());
            assert_eq!(auth.net_sales().unwrap(), 45000);
            verify_shop(&auth);
            db.transaction(|tx| {
                let expected = (data, 250000_i64, 2550_i64, 425_i64, "2026-12-05".to_owned(), "EGP".to_owned());
                let actual = tx.query_row(
                    "SELECT item.name_snapshot, item.quantity_microunits, invoice.total_minor,
                     item.historical_cost_minor, invoice.business_date, invoice.currency
                     FROM invoice_items item JOIN invoices invoice ON item.invoice_id = invoice.id WHERE item.id = ?1",
                    [ITEM_ID], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?, row.get(5)?)),
                )?;
                assert_eq!(actual, expected);
                Ok(())
            }).unwrap();
            println!(
                "Verified {origin} backup records and login on {} with SQLite {}",
                env::consts::OS,
                db.sqlite_version().unwrap()
            );
        }
        _ => panic!("invalid synthetic operation"),
    }
}
