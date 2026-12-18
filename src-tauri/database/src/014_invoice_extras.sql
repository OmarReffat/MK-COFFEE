ALTER TABLE inventory_items ADD COLUMN extra_price_minor INTEGER NOT NULL DEFAULT 0 CHECK(extra_price_minor BETWEEN 0 AND 9000000000000);
ALTER TABLE order_extras ADD COLUMN unit_price_minor INTEGER NOT NULL DEFAULT 0 CHECK(unit_price_minor BETWEEN 0 AND 9000000000000);
DROP VIEW open_stock_requirements;
CREATE VIEW open_stock_requirements AS
SELECT o.id AS order_id, l.id AS line_id, s.item_id, l.quantity_microunits/1000000 AS quantity, 1 AS direct
FROM orders o JOIN order_items l ON l.order_id=o.id
JOIN product_variants v ON v.id=l.variant_id JOIN product_stock_links s ON s.product_id=v.product_id
WHERE o.status='open'
UNION ALL
SELECT o.id,l.id,i.item_id,i.quantity*(l.quantity_microunits/1000000),0
FROM order_ingredients i JOIN order_items l ON l.id=i.line_id JOIN orders o ON o.id=l.order_id
WHERE o.status='open' AND (i.condition='always' OR (i.condition='takeaway' AND o.table_id IS NULL)
    OR (i.condition='dine_in' AND o.table_id IS NOT NULL))
UNION ALL
SELECT o.id,'extra:'||o.id||':'||e.item_id,e.item_id,e.quantity,1
FROM order_extras e JOIN orders o ON o.id=e.order_id WHERE o.status='open';
