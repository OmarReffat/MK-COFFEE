use super::*;

#[derive(Debug, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum ArchiveRequest {
    Inspect {
        id: String,
        inventory: bool,
    },
    Delete {
        id: String,
        inventory: bool,
        reason: String,
        password: String,
    },
    ResolveDuplicate {
        canonical: String,
        redundant: String,
        balance: i64,
        reason: String,
        password: String,
    },
    List,
    Restore {
        id: String,
    },
}

fn inventory_dependencies(tx: &Transaction<'_>, id: &str) -> Result<Vec<Value>> {
    read_rows(tx, "SELECT p.name,'stock',NULL FROM product_stock_links l JOIN products p ON p.id=l.product_id
        WHERE l.item_id=?1 AND p.deleted_at IS NULL UNION ALL
        SELECT p.name,i.condition,i.quantity FROM product_ingredients i JOIN products p ON p.id=i.product_id
        WHERE i.item_id=?1 AND p.deleted_at IS NULL", [id], |r| Ok(json!({
            "name":r.get::<_,String>(0)?,"condition":r.get::<_,String>(1)?,"quantity":r.get::<_,Option<i64>>(2)?
        })))
}

pub(super) fn execute(tx: &Transaction<'_>, actor: &str, request: ArchiveRequest) -> Reply {
    let hash:Option<String>=tx.query_row("SELECT u.password_hash FROM users u WHERE u.id=?1 AND EXISTS(
        SELECT 1 FROM user_roles ur JOIN roles r ON r.id=ur.role_id WHERE ur.user_id=u.id AND r.code='owner')",
        [actor],|r|r.get(0)).optional()?;
    let Some(hash) = hash else {
        return Ok(Err(AuthError::Forbidden));
    };
    match request {
        ArchiveRequest::ResolveDuplicate {canonical,redundant,balance,reason,password} => {
            let reason=reason.trim();
            if canonical==redundant || !(0..=CAP).contains(&balance) || reason.is_empty() || !valid_text(reason,300) {
                return Ok(Err(AuthError::InvalidStock));
            }
            if password.len()>256 || !crate::auth::verify_password(&password,&hash) {return Ok(Err(AuthError::InvalidCredentials));}
            let read=|id:&str|->Result<Option<(String,String,i64)>>{
                Ok(tx.query_row("SELECT name,unit_id,on_hand FROM inventory_items WHERE id=?1 AND deleted_at IS NULL",[id],
                    |r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional()?)
            };
            let (Some((_,unit,prior)),Some((name,other_unit,other_prior)))=(read(&canonical)?,read(&redundant)?) else {
                return Ok(Err(AuthError::InvalidStock));
            };
            if unit!=other_unit || tx.query_row("SELECT EXISTS(SELECT 1 FROM open_stock_requirements WHERE item_id IN (?1,?2)
                UNION ALL SELECT 1 FROM product_ingredients a JOIN product_ingredients b ON a.product_id=b.product_id AND a.condition=b.condition
                WHERE a.item_id=?1 AND b.item_id=?2
                UNION ALL SELECT 1 FROM product_stock_links l JOIN product_ingredients i ON i.product_id=l.product_id
                WHERE (l.item_id=?1 AND i.item_id=?2) OR (l.item_id=?2 AND i.item_id=?1))",
                params![canonical,redundant],|r|r.get::<_,bool>(0))? {
                return Ok(Err(AuthError::CatalogInUse));
            }
            let mut stmt=tx.prepare("SELECT product_id FROM product_stock_links WHERE item_id=?1")?;
            let products=stmt.query_map([&redundant],|r|r.get::<_,String>(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
            for product in products {
                tx.execute("UPDATE products SET linked_inventory_id=?2 WHERE id=?1",params![product,canonical])?;
            }
            tx.execute("UPDATE inventory_items SET product_id=NULL WHERE id=?1",[&redundant])?;
            tx.execute("UPDATE product_ingredients SET item_id=?2 WHERE item_id=?1",params![redundant,canonical])?;
            for (item,delta) in [(&canonical,balance-prior),(&redundant,-other_prior)] {
                if delta!=0 {
                    record(tx,Change{item,actor,delta,kind:"adjustment",reason,operation:&Uuid::new_v4().to_string(),order:None,invoice_line:None})?;
                }
            }
            tx.execute("UPDATE inventory_items SET deleted_at=strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id=?1",[&redundant])?;
            tx.execute("INSERT OR REPLACE INTO deleted_catalog_entries(id,kind,name,reason,actor_id,permanent)
                VALUES(?1,'inventory',?2,?3,?4,0)",params![redundant,name,reason,actor])?;
            audit_entity(tx,actor,"catalog.duplicate_archived",&redundant)?;
            audit_entity(tx,actor,"catalog.duplicate_canonical",&canonical)?;
            Ok(Ok(json!(canonical)))
        }
        ArchiveRequest::Inspect{id,inventory} => Ok(Ok(json!(if inventory {inventory_dependencies(tx,&id)?}else{vec![]}))),
        ArchiveRequest::List => Ok(Ok(json!(read_rows(tx,
            "SELECT id,kind,name,reason,deleted_at FROM deleted_catalog_entries WHERE restored_at IS NULL AND permanent=0 ORDER BY deleted_at DESC",
            [],|r|Ok(json!({"id":r.get::<_,String>(0)?,"kind":r.get::<_,String>(1)?,"name":r.get::<_,String>(2)?,
                "reason":r.get::<_,String>(3)?,"date":r.get::<_,String>(4)?})))?))),
        ArchiveRequest::Restore{id} => {
            let kind:Option<String>=tx.query_row("SELECT kind FROM deleted_catalog_entries WHERE id=?1 AND permanent=0 AND restored_at IS NULL",
                [&id],|r|r.get(0)).optional()?;
            let Some(kind)=kind else {return Ok(Err(AuthError::InvalidCatalog));};
            let table=if kind=="inventory"{"inventory_items"}else{"products"};
            if kind=="product" && tx.query_row("SELECT EXISTS(SELECT 1 FROM product_stock_links l JOIN inventory_items s ON s.id=l.item_id
                WHERE l.product_id=?1 AND s.deleted_at IS NOT NULL UNION ALL SELECT 1 FROM product_ingredients i
                JOIN inventory_items s ON s.id=i.item_id WHERE i.product_id=?1 AND s.deleted_at IS NOT NULL)",[&id],|r|r.get::<_,bool>(0))? {
                return Ok(Err(AuthError::CatalogInUse));
            }
            tx.execute(&format!("UPDATE {table} SET deleted_at=NULL WHERE id=?1"),[&id])?;
            tx.execute("UPDATE deleted_catalog_entries SET restored_at=strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id=?1",[&id])?;
            audit_entity(tx,actor,"catalog.restored",&id)?;
            Ok(Ok(json!(id)))
        }
        ArchiveRequest::Delete{id,inventory,reason,password} => {
            let reason=reason.trim();
            if reason.is_empty() || !valid_text(reason,300) { return Ok(Err(AuthError::InvalidReason)); }
            if password.len()>256 || !crate::auth::verify_password(&password,&hash) {return Ok(Err(AuthError::InvalidCredentials));}
            let (table,kind)=if inventory {("inventory_items","inventory")}else{("products","product")};
            let name:Option<String>=tx.query_row(&format!("SELECT name FROM {table} WHERE id=?1 AND deleted_at IS NULL"),[&id],|r|r.get(0)).optional()?;
            let Some(name)=name else {return Ok(Err(AuthError::InvalidCatalog));};
            let blocked=if inventory {
                !inventory_dependencies(tx,&id)?.is_empty() || tx.query_row("SELECT EXISTS(SELECT 1 FROM inventory_items WHERE id=?1 AND on_hand<>0
                    UNION ALL SELECT 1 FROM open_stock_requirements WHERE item_id=?1)",[&id],|r|r.get::<_,bool>(0))?
            } else {
                tx.query_row("SELECT EXISTS(SELECT 1 FROM product_variants v JOIN order_items l ON l.variant_id=v.id
                    JOIN orders o ON o.id=l.order_id WHERE v.product_id=?1 AND o.status='open'
                    UNION ALL SELECT 1 FROM product_stock_links x JOIN inventory_items s ON s.id=x.item_id
                    WHERE x.product_id=?1 AND (s.on_hand<>0 OR EXISTS(SELECT 1 FROM open_stock_requirements r WHERE r.item_id=s.id)))",
                    [&id],|r|r.get::<_,bool>(0))?
            };
            if blocked {return Ok(Err(AuthError::CatalogInUse));}
            let historical=if inventory {
                tx.query_row("SELECT EXISTS(SELECT 1 FROM inventory_transactions WHERE inventory_item_id=?1 UNION ALL
                    SELECT 1 FROM purchase_items WHERE inventory_item_id=?1 UNION ALL SELECT 1 FROM product_stock_links WHERE item_id=?1
                    UNION ALL SELECT 1 FROM order_ingredients WHERE item_id=?1 UNION ALL SELECT 1 FROM product_ingredients WHERE item_id=?1
                    UNION ALL SELECT 1 FROM order_extras WHERE item_id=?1 UNION ALL SELECT 1 FROM recipe_ingredients WHERE inventory_item_id=?1)",[&id],|r|r.get::<_,bool>(0))?
            } else {
                tx.query_row("SELECT EXISTS(SELECT 1 FROM order_items l JOIN product_variants v ON v.id=l.variant_id WHERE v.product_id=?1
                    UNION ALL SELECT 1 FROM invoice_items l JOIN product_variants v ON v.id=l.variant_id WHERE v.product_id=?1
                    UNION ALL SELECT 1 FROM recipes r JOIN product_variants v ON v.id=r.variant_id WHERE v.product_id=?1
                    UNION ALL SELECT 1 FROM product_stock_links WHERE product_id=?1 UNION ALL SELECT 1 FROM product_ingredients WHERE product_id=?1)",
                    [&id],|r|r.get::<_,bool>(0))?
            };
            if historical {
                tx.execute(&format!("UPDATE {table} SET deleted_at=strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id=?1"),[&id])?;
            } else {
                if !inventory {tx.execute("DELETE FROM product_variants WHERE product_id=?1",[&id])?;}
                tx.execute(&format!("DELETE FROM {table} WHERE id=?1"),[&id])?;
            }
            tx.execute("INSERT OR REPLACE INTO deleted_catalog_entries(id,kind,name,reason,actor_id,permanent)
                VALUES(?1,?2,?3,?4,?5,?6)",params![id,kind,name,reason,actor,!historical])?;
            audit_entity(tx,actor,"catalog.deleted",&id)?;
            Ok(Ok(json!(id)))
        }
    }
}
