ALTER TABLE product_categories ADD COLUMN active INTEGER NOT NULL DEFAULT 1 CHECK(active IN (0,1));
ALTER TABLE products ADD COLUMN translated_name TEXT;
ALTER TABLE products ADD COLUMN active INTEGER NOT NULL DEFAULT 1 CHECK(active IN (0,1));
ALTER TABLE products ADD COLUMN cost_minor INTEGER CHECK(cost_minor >= 0);
ALTER TABLE products ADD COLUMN image TEXT CHECK(length(image) <= 699080);
ALTER TABLE products ADD COLUMN created_at TEXT NOT NULL DEFAULT '';
ALTER TABLE products ADD COLUMN updated_at TEXT NOT NULL DEFAULT '';
UPDATE products SET created_at = strftime('%Y-%m-%dT%H:%M:%fZ','now'), updated_at = strftime('%Y-%m-%dT%H:%M:%fZ','now');
ALTER TABLE product_variants ADD COLUMN pos_unit INTEGER NOT NULL DEFAULT 0 CHECK(pos_unit IN (0,1));
CREATE UNIQUE INDEX product_pos_unit ON product_variants(product_id) WHERE pos_unit = 1;
INSERT INTO units(id, symbol, name) VALUES ('3142b44a-642b-4e25-9471-cf02554cc251','each','Each') ON CONFLICT(symbol) DO NOTHING;

ALTER TABLE orders ADD COLUMN status TEXT NOT NULL DEFAULT 'legacy' CHECK(status IN ('legacy','open','completed','cancelled'));
ALTER TABLE orders ADD COLUMN revision INTEGER NOT NULL DEFAULT 0 CHECK(revision >= 0);
ALTER TABLE orders ADD COLUMN opened_by TEXT REFERENCES users(id);
ALTER TABLE orders ADD COLUMN discount_kind TEXT NOT NULL DEFAULT 'none' CHECK(discount_kind IN ('none','fixed','percent'));
ALTER TABLE orders ADD COLUMN discount_value INTEGER NOT NULL DEFAULT 0 CHECK(discount_value >= 0);
ALTER TABLE orders ADD COLUMN cancelled_by TEXT REFERENCES users(id);
ALTER TABLE orders ADD COLUMN cancelled_at TEXT;
ALTER TABLE orders ADD COLUMN cancel_reason TEXT;
CREATE UNIQUE INDEX active_order_per_table ON orders(table_id) WHERE status = 'open' AND table_id IS NOT NULL;
CREATE INDEX orders_status_opened ON orders(status, opened_at);
ALTER TABLE order_items ADD COLUMN pos_name TEXT;
ALTER TABLE order_items ADD COLUMN pos_translated_name TEXT;
ALTER TABLE order_items ADD COLUMN pos_unit_cost INTEGER CHECK(pos_unit_cost >= 0);
CREATE UNIQUE INDEX pos_order_line ON order_items(order_id, variant_id) WHERE pos_name IS NOT NULL;

ALTER TABLE invoices ADD COLUMN number INTEGER CHECK(number > 0);
ALTER TABLE invoices ADD COLUMN subtotal_minor INTEGER CHECK(subtotal_minor >= 0);
ALTER TABLE invoices ADD COLUMN discount_minor INTEGER CHECK(discount_minor >= 0);
ALTER TABLE invoices ADD COLUMN cashier_id TEXT REFERENCES users(id);
ALTER TABLE invoices ADD COLUMN cashier_name TEXT;
ALTER TABLE invoices ADD COLUMN table_number INTEGER;
ALTER TABLE invoices ADD COLUMN table_name TEXT;
CREATE UNIQUE INDEX invoice_pos_number ON invoices(number) WHERE number IS NOT NULL;
CREATE UNIQUE INDEX invoice_pos_order ON invoices(order_id) WHERE number IS NOT NULL;
CREATE INDEX invoice_pos_recent ON invoices(number DESC, business_date) WHERE number IS NOT NULL;
ALTER TABLE invoice_items ADD COLUMN translated_snapshot TEXT;

-- Preserve legacy tender and register records while allowing a zero-value POS settlement.
ALTER TABLE cash_register_transactions RENAME TO register_before_pos;
ALTER TABLE payments RENAME TO payments_before_pos;
CREATE TABLE payments (
    id TEXT PRIMARY KEY CHECK(length(id) = 36),
    invoice_id TEXT NOT NULL REFERENCES invoices(id),
    amount_minor INTEGER NOT NULL,
    method TEXT NOT NULL,
    received_at TEXT NOT NULL,
    cash_received_minor INTEGER CHECK(cash_received_minor >= 0),
    cash_change_minor INTEGER CHECK(cash_change_minor >= 0),
    pos INTEGER NOT NULL DEFAULT 0 CHECK(pos IN (0,1)),
    CHECK((pos = 0 AND amount_minor <> 0) OR (pos = 1 AND amount_minor >= 0))
) STRICT;
INSERT INTO payments(id, invoice_id, amount_minor, method, received_at)
SELECT id, invoice_id, amount_minor, method, received_at FROM payments_before_pos;
CREATE TABLE cash_register_transactions (
    id TEXT PRIMARY KEY CHECK(length(id) = 36),
    shift_id TEXT NOT NULL REFERENCES shifts(id),
    payment_id TEXT REFERENCES payments(id),
    amount_minor INTEGER NOT NULL CHECK(amount_minor <> 0),
    recorded_at TEXT NOT NULL
) STRICT;
INSERT INTO cash_register_transactions SELECT * FROM register_before_pos;
DROP TABLE register_before_pos;
DROP TABLE payments_before_pos;
CREATE INDEX payments_by_invoice ON payments(invoice_id);
CREATE INDEX register_transactions_by_shift ON cash_register_transactions(shift_id);
CREATE UNIQUE INDEX one_pos_payment ON payments(invoice_id) WHERE pos = 1;

INSERT INTO permissions(code) VALUES ('pos.discount'), ('pos.cancel'), ('invoices.read');
INSERT INTO role_permissions(role_id, permission)
SELECT id, permission FROM roles CROSS JOIN (
    SELECT 'pos.discount' AS permission UNION ALL SELECT 'pos.cancel' UNION ALL SELECT 'invoices.read'
)
WHERE code IN ('owner','manager') OR (code = 'cashier' AND permission = 'invoices.read');
