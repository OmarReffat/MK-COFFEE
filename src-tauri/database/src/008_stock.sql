ALTER TABLE products ADD COLUMN product_type TEXT NOT NULL DEFAULT 'regular' CHECK(product_type IN ('regular','stock','weight'));
ALTER TABLE inventory_items ADD COLUMN product_id TEXT REFERENCES products(id);
ALTER TABLE inventory_items ADD COLUMN on_hand INTEGER NOT NULL DEFAULT 0 CHECK(on_hand BETWEEN 0 AND 1000000000);
ALTER TABLE inventory_items ADD COLUMN minimum INTEGER NOT NULL DEFAULT 0 CHECK(minimum BETWEEN 0 AND 1000000000);
ALTER TABLE inventory_items ADD COLUMN measure_label TEXT NOT NULL DEFAULT '';
CREATE UNIQUE INDEX inventory_product ON inventory_items(product_id) WHERE product_id IS NOT NULL;
INSERT INTO units(id,symbol,name) VALUES ('3142b44a-642b-4e25-9471-cf02554cc252','g','Gram') ON CONFLICT(symbol) DO NOTHING;

ALTER TABLE inventory_transactions ADD COLUMN kind TEXT;
ALTER TABLE inventory_transactions ADD COLUMN previous_balance INTEGER;
ALTER TABLE inventory_transactions ADD COLUMN resulting_balance INTEGER;
ALTER TABLE inventory_transactions ADD COLUMN actor_id TEXT REFERENCES users(id);
ALTER TABLE inventory_transactions ADD COLUMN order_id TEXT REFERENCES orders(id);
ALTER TABLE inventory_transactions ADD COLUMN operation_ref TEXT;
CREATE UNIQUE INDEX inventory_operation ON inventory_transactions(operation_ref) WHERE operation_ref IS NOT NULL;
CREATE INDEX inventory_by_invoice_item ON inventory_transactions(invoice_item_id);
CREATE INDEX reservations_by_variant ON order_items(variant_id,order_id);
ALTER TABLE order_items ADD COLUMN sale_measure TEXT NOT NULL DEFAULT 'unit' CHECK(sale_measure IN ('unit','gram'));
ALTER TABLE invoice_items ADD COLUMN sale_measure TEXT NOT NULL DEFAULT 'unit' CHECK(sale_measure IN ('unit','gram'));
