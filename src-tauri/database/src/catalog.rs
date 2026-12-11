use crate::{
    auth::{audit_entity, Auth, AuthError},
    pos::MAX_MINOR,
    stock::{self, Balance, StockConfig},
};
use base64::{engine::general_purpose::STANDARD, Engine};
use image::{ImageFormat, ImageReader, Limits};
use rusqlite::{params, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};
use std::io::Cursor;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum CatalogAction {
    Read,
    Manage,
    SaveCategory {
        id: Option<String>,
        name: String,
        active: bool,
    },
    DeleteCategory {
        id: String,
    },
    SaveProduct {
        id: Option<String>,
        name: String,
        translated_name: Option<String>,
        category_id: String,
        price_minor: i64,
        cost_minor: Option<i64>,
        active: bool,
        image: ImageEdit,
        stock: Option<StockConfig>,
    },
    SaveNewStockProduct {
        product: Box<CatalogAction>,
    },
    SaveLinkedProduct {
        product: Box<CatalogAction>,
        item_id: String,
        weighed: bool,
    },
    DeleteProduct {
        id: String,
    },
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum ImageEdit {
    Keep,
    Remove,
    Replace { data: String },
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Category {
    pub id: String,
    pub name: String,
    pub active: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Product {
    pub id: String,
    pub name: String,
    pub translated_name: Option<String>,
    pub category_id: String,
    pub price_minor: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cost_minor: Option<i64>,
    pub image: Option<String>,
    pub active: bool,
    pub created_at: String,
    pub updated_at: String,
    pub product_type: String,
    pub stock: Option<Balance>,
}

#[derive(Debug, Serialize)]
pub struct Catalog {
    pub categories: Vec<Category>,
    pub products: Vec<Product>,
}

pub(crate) fn valid_text(value: &str, max: usize) -> bool {
    value.chars().count() <= max && !value.chars().any(char::is_control)
}

fn checked_image(data: &str) -> Result<String, AuthError> {
    const MAX_IMAGE_BYTES: usize = 512 * 1024;
    let (prefix, encoded) = data.split_once(',').ok_or(AuthError::InvalidImage)?;
    let format = match prefix {
        "data:image/png;base64" => ImageFormat::Png,
        "data:image/jpeg;base64" => ImageFormat::Jpeg,
        _ => return Err(AuthError::InvalidImage),
    };
    if encoded.len() > MAX_IMAGE_BYTES.div_ceil(3) * 4 {
        return Err(AuthError::InvalidImage);
    }
    let bytes = STANDARD
        .decode(encoded)
        .map_err(|_| AuthError::InvalidImage)?;
    if bytes.len() > MAX_IMAGE_BYTES || image::guess_format(&bytes).ok() != Some(format) {
        return Err(AuthError::InvalidImage);
    }
    let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
    let mut limits = Limits::default();
    limits.max_image_width = Some(1024);
    limits.max_image_height = Some(1024);
    limits.max_alloc = Some(12 * 1024 * 1024);
    reader.limits(limits);
    reader.decode().map_err(|_| AuthError::InvalidImage)?;
    Ok(data.to_owned())
}

fn snapshot(tx: &Transaction<'_>, management: bool) -> crate::Result<Catalog> {
    let mut categories = tx.prepare(
        "SELECT id,name,active FROM product_categories WHERE ?1 OR active=1 ORDER BY name,id",
    )?;
    let categories = categories
        .query_map([management], |r| {
            Ok(Category {
                id: r.get(0)?,
                name: r.get(1)?,
                active: r.get(2)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    let mut products = tx.prepare(
        "SELECT p.id,p.name,p.translated_name,p.category_id,v.price_minor,
                CASE WHEN ?1 THEN p.cost_minor END,p.image,p.active,p.created_at,p.updated_at,p.product_type
         FROM products p JOIN product_variants v ON v.product_id=p.id AND v.pos_unit=1
         JOIN product_categories c ON c.id=p.category_id
         WHERE p.deleted_at IS NULL AND (?1 OR (p.active=1 AND c.active=1)) ORDER BY p.name,p.id",
    )?;
    let mut products = products
        .query_map([management], |r| {
            Ok(Product {
                id: r.get(0)?,
                name: r.get(1)?,
                translated_name: r.get(2)?,
                category_id: r.get(3)?,
                price_minor: r.get(4)?,
                cost_minor: r.get(5)?,
                image: r.get(6)?,
                active: r.get(7)?,
                created_at: r.get(8)?,
                updated_at: r.get(9)?,
                product_type: r.get(10)?,
                stock: None,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for product in &mut products {
        product.stock = stock::balance(tx, &product.id)?;
    }
    Ok(Catalog {
        categories,
        products,
    })
}

fn mutate(
    tx: &Transaction<'_>,
    actor: &str,
    action: CatalogAction,
) -> crate::Result<Result<(), AuthError>> {
    let (event, id) = match action {
        CatalogAction::Read | CatalogAction::Manage => return Ok(Ok(())),
        CatalogAction::SaveCategory { id, name, active } => {
            let name = name.trim();
            if name.is_empty() || !valid_text(name, 80) || tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM product_categories WHERE name=?1 AND id IS NOT ?2)", params![name,id], |r| r.get::<_,bool>(0),
            )? {
                return Ok(Err(AuthError::InvalidCatalog));
            }
            if let Some(id) = id {
                if tx.execute(
                    "UPDATE product_categories SET name=?1,active=?2 WHERE id=?3",
                    params![name, active, id],
                )? == 0
                {
                    return Ok(Err(AuthError::InvalidCatalog));
                }
                ("category.updated", id)
            } else {
                let id = Uuid::new_v4().to_string();
                tx.execute(
                    "INSERT INTO product_categories(id,name,active) VALUES(?1,?2,?3)",
                    params![id, name, active],
                )?;
                ("category.created", id)
            }
        }
        CatalogAction::DeleteCategory { id } => {
            if tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM products WHERE category_id=?1)",
                [&id],
                |r| r.get::<_, bool>(0),
            )? {
                return Ok(Err(AuthError::CatalogInUse));
            }
            if tx.execute("DELETE FROM product_categories WHERE id=?1", [&id])? == 0 {
                return Ok(Err(AuthError::InvalidCatalog));
            }
            ("category.deleted", id)
        }
        CatalogAction::SaveProduct {
            id,
            name,
            translated_name,
            category_id,
            price_minor,
            cost_minor,
            active,
            image,
            stock,
        } => {
            let name = name.trim();
            let translated = translated_name
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty());
            if name.is_empty()
                || !valid_text(name, 120)
                || translated.is_some_and(|s| !valid_text(s, 120))
                || !(0..=MAX_MINOR).contains(&price_minor)
                || cost_minor.is_some_and(|n| !(0..=MAX_MINOR).contains(&n))
                || !tx.query_row(
                    "SELECT EXISTS(SELECT 1 FROM product_categories WHERE id=?1)",
                    [&category_id],
                    |r| r.get::<_, bool>(0),
                )?
            {
                return Ok(Err(AuthError::InvalidCatalog));
            }
            let replace = !matches!(image, ImageEdit::Keep);
            let image = match image {
                ImageEdit::Keep | ImageEdit::Remove => None,
                ImageEdit::Replace { data } => match checked_image(&data) {
                    Ok(data) => Some(data),
                    Err(error) => return Ok(Err(error)),
                },
            };
            let (event, id) = if let Some(id) = id {
                if tx.execute(
                    "UPDATE product_variants SET price_minor=?1 WHERE product_id=?2 AND pos_unit=1 AND EXISTS(SELECT 1 FROM products WHERE id=?2 AND deleted_at IS NULL)",
                    params![price_minor, id],
                )? == 0
                {
                    return Ok(Err(AuthError::InvalidCatalog));
                }
                tx.execute("UPDATE products SET name=?1,translated_name=?2,category_id=?3,cost_minor=?4,active=?5,
                            image=CASE WHEN ?6 THEN ?7 ELSE image END,updated_at=strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id=?8",
                    params![name,translated,category_id,cost_minor,active,replace,image,id])?;
                ("product.updated", id)
            } else {
                let id = Uuid::new_v4().to_string();
                tx.execute("INSERT INTO products(id,name,translated_name,category_id,cost_minor,active,image,created_at,updated_at)
                            VALUES(?1,?2,?3,?4,?5,?6,?7,strftime('%Y-%m-%dT%H:%M:%fZ','now'),strftime('%Y-%m-%dT%H:%M:%fZ','now'))",
                    params![id,name,translated,category_id,cost_minor,active,image])?;
                tx.execute(
                    "INSERT INTO product_variants(id,product_id,unit_id,name,price_minor,pos_unit)
                            SELECT ?1,?2,id,'Each',?3,1 FROM units WHERE symbol='each'",
                    params![Uuid::new_v4().to_string(), id, price_minor],
                )?;
                ("product.created", id)
            };
            if let Some(config) = stock {
                if let Err(error) = stock::configure(tx, actor, &id, config)? {
                    return Ok(Err(error));
                }
            }
            (event, id)
        }
        CatalogAction::SaveNewStockProduct { product } => {
            let CatalogAction::SaveProduct {
                id: Some(id),
                stock: Some(_),
                ..
            } = &*product
            else {
                return Ok(Err(AuthError::InvalidCatalog));
            };
            if tx.query_row("SELECT EXISTS(SELECT 1 FROM order_items l JOIN orders o ON o.id=l.order_id JOIN product_variants v ON v.id=l.variant_id
                WHERE v.product_id=?1 AND o.status='open')",[id],|r|r.get::<_,bool>(0))? {return Ok(Err(AuthError::StockTypeLocked));}
            tx.execute(
                "UPDATE inventory_items SET product_id=NULL WHERE product_id=?1",
                [id],
            )?;
            tx.execute(
                "UPDATE products SET linked_inventory_id=NULL WHERE id=?1",
                [id],
            )?;
            return mutate(tx, actor, *product);
        }
        CatalogAction::SaveLinkedProduct {
            product,
            item_id,
            weighed,
        } => {
            let CatalogAction::SaveProduct {
                id,
                name,
                translated_name,
                category_id,
                price_minor,
                cost_minor,
                active,
                image,
                ..
            } = *product
            else {
                return Ok(Err(AuthError::InvalidCatalog));
            };
            let existing = id.is_some();
            let id = id.unwrap_or_else(|| Uuid::new_v4().to_string());
            let kind = if weighed { "weight" } else { "stock" };
            let unit: Option<(String, String)> = tx.query_row(
                "SELECT u.id,u.symbol FROM inventory_items s JOIN units u ON s.unit_id=u.id WHERE s.id=?1 AND s.active=1 AND s.deleted_at IS NULL",
                [&item_id], |r| Ok((r.get(0)?,r.get(1)?))).optional()?;
            let Some((unit_id, symbol)) = unit else {
                return Ok(Err(AuthError::InvalidStock));
            };
            if (weighed && symbol != "g")
                || (!weighed
                    && !matches!(
                        symbol.as_str(),
                        "each" | "bottle" | "can" | "sachet" | "tea_bag"
                    ))
            {
                return Ok(Err(AuthError::InvalidStock));
            }
            if existing && tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM order_items l JOIN orders o ON o.id=l.order_id JOIN product_variants v ON v.id=l.variant_id
                 WHERE v.product_id=?1 AND o.status='open' AND NOT EXISTS(SELECT 1 FROM product_stock_links x
                 JOIN products p ON p.id=x.product_id WHERE x.product_id=?1 AND x.item_id=?2 AND p.product_type=?3))",
                params![id,item_id,kind],|r|r.get::<_,bool>(0))? {
                return Ok(Err(AuthError::StockTypeLocked));
            }
            if !existing {
                tx.execute(
                    "INSERT INTO products(id,name) VALUES(?1,?2)",
                    params![id, name],
                )?;
                tx.execute(
                    "INSERT INTO product_variants(id,product_id,unit_id,name,price_minor,pos_unit)
                    VALUES(?1,?2,?3,'Each',?4,1)",
                    params![Uuid::new_v4().to_string(), id, unit_id, price_minor],
                )?;
            }
            if let Err(error) = mutate(
                tx,
                actor,
                CatalogAction::SaveProduct {
                    id: Some(id.clone()),
                    name,
                    translated_name,
                    category_id,
                    price_minor,
                    cost_minor,
                    active,
                    image,
                    stock: None,
                },
            )? {
                return Ok(Err(error));
            }
            if tx.query_row("SELECT EXISTS(SELECT 1 FROM product_ingredients WHERE product_id=?1 AND (item_id=?2 OR ?3))",
                params![id,item_id,weighed], |r|r.get::<_,bool>(0))? { return Ok(Err(AuthError::InvalidStock)); }
            tx.execute(
                "UPDATE inventory_items SET product_id=NULL WHERE product_id=?1 AND id<>?2",
                params![id, item_id],
            )?;
            tx.execute(
                "UPDATE products SET product_type=?2,linked_inventory_id=?3 WHERE id=?1",
                params![id, kind, item_id],
            )?;
            tx.execute(
                "UPDATE product_variants SET unit_id=?2 WHERE product_id=?1 AND pos_unit=1",
                params![id, unit_id],
            )?;
            ("product.stock_linked", id)
        }
        CatalogAction::DeleteProduct { .. } => return Ok(Err(AuthError::Forbidden)),
    };
    audit_entity(tx, actor, event, &id)?;
    Ok(Ok(()))
}

impl Auth {
    pub fn catalog_action(&self, action: CatalogAction) -> Result<Catalog, AuthError> {
        let management = !matches!(action, CatalogAction::Read);
        let required = if management {
            "products.manage"
        } else {
            "products.read"
        };
        self.authorized(&[required], |tx, actor| {
            tx.execute_batch("SAVEPOINT catalog_action")?;
            let result = mutate(tx, actor, action)?;
            if result.is_err() {
                tx.execute_batch("ROLLBACK TO catalog_action")?;
            }
            tx.execute_batch("RELEASE catalog_action")?;
            match result {
                Ok(()) => Ok(Ok(snapshot(tx, management)?)),
                Err(error) => Ok(Err(error)),
            }
        })
    }
}
