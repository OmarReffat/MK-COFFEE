ALTER TABLE products ADD COLUMN linked_inventory_id TEXT REFERENCES inventory_items(id);
CREATE INDEX product_inventory_link ON products(linked_inventory_id);
CREATE VIEW product_stock_links AS
SELECT p.id AS product_id,COALESCE(p.linked_inventory_id,s.id) AS item_id
FROM products p LEFT JOIN inventory_items s ON s.product_id=p.id
WHERE p.linked_inventory_id IS NOT NULL OR s.id IS NOT NULL;
DROP VIEW open_stock_requirements;
CREATE VIEW open_stock_requirements AS
SELECT o.id AS order_id, l.id AS line_id, s.item_id AS item_id, l.quantity_microunits/1000000 AS quantity, 1 AS direct
FROM orders o JOIN order_items l ON l.order_id=o.id
JOIN product_variants v ON v.id=l.variant_id JOIN product_stock_links s ON s.product_id=v.product_id
WHERE o.status='open'
UNION ALL
SELECT o.id,l.id,i.item_id,i.quantity*(l.quantity_microunits/1000000),0
FROM order_ingredients i JOIN order_items l ON l.id=i.line_id JOIN orders o ON o.id=l.order_id
WHERE o.status='open' AND (i.condition='always' OR (i.condition='takeaway' AND o.table_id IS NULL)
    OR (i.condition='dine_in' AND o.table_id IS NOT NULL))
UNION ALL
SELECT o.id,(SELECT id FROM order_items WHERE order_id=o.id ORDER BY rowid LIMIT 1),e.item_id,e.quantity,0
FROM order_extras e JOIN orders o ON o.id=e.order_id WHERE o.status='open';
ALTER TABLE products ADD COLUMN deleted_at TEXT;
ALTER TABLE inventory_items ADD COLUMN deleted_at TEXT;
CREATE TABLE deleted_catalog_entries (
    id TEXT PRIMARY KEY,
    kind TEXT NOT NULL CHECK(kind IN ('product','inventory')),
    name TEXT NOT NULL,
    reason TEXT NOT NULL,
    actor_id TEXT NOT NULL REFERENCES users(id),
    permanent INTEGER NOT NULL CHECK(permanent IN (0,1)),
    deleted_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    restored_at TEXT
) STRICT;
