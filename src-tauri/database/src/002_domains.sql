CREATE TABLE users (
    id TEXT PRIMARY KEY CHECK(length(id) = 36),
    username TEXT NOT NULL COLLATE NOCASE UNIQUE CHECK(length(username) BETWEEN 3 AND 64),
    display_name TEXT NOT NULL,
    password_hash TEXT NOT NULL,
    active INTEGER NOT NULL DEFAULT 1 CHECK(active IN (0,1)),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
) STRICT;

CREATE TABLE roles (
    id TEXT PRIMARY KEY CHECK(length(id) = 36),
    code TEXT NOT NULL UNIQUE
) STRICT;

CREATE TABLE audit_events (
    id TEXT PRIMARY KEY CHECK(length(id) = 36),
    actor_id TEXT REFERENCES users(id),
    action TEXT NOT NULL,
    entity_id TEXT,
    recorded_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
) STRICT;

CREATE TABLE backup_history (
    id TEXT PRIMARY KEY CHECK(length(id) = 36),
    actor_id TEXT REFERENCES users(id),
    created_at TEXT NOT NULL,
    schema_version INTEGER NOT NULL CHECK(schema_version > 0),
    size_bytes INTEGER NOT NULL CHECK(size_bytes > 0)
) STRICT;

CREATE TABLE units (
    id TEXT PRIMARY KEY CHECK(length(id) = 36),
    symbol TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL
) STRICT;

CREATE TABLE product_categories (
    id TEXT PRIMARY KEY CHECK(length(id) = 36),
    name TEXT NOT NULL UNIQUE
) STRICT;

CREATE TABLE products (
    id TEXT PRIMARY KEY CHECK(length(id) = 36),
    category_id TEXT REFERENCES product_categories(id),
    name TEXT NOT NULL
) STRICT;

CREATE TABLE product_variants (
    id TEXT PRIMARY KEY CHECK(length(id) = 36),
    product_id TEXT NOT NULL REFERENCES products(id),
    unit_id TEXT NOT NULL REFERENCES units(id),
    name TEXT NOT NULL,
    price_minor INTEGER NOT NULL CHECK(price_minor >= 0),
    UNIQUE(product_id, name)
) STRICT;

CREATE TABLE inventory_items (
    id TEXT PRIMARY KEY CHECK(length(id) = 36),
    unit_id TEXT NOT NULL REFERENCES units(id),
    name TEXT NOT NULL
) STRICT;

CREATE TABLE recipes (
    id TEXT PRIMARY KEY CHECK(length(id) = 36),
    variant_id TEXT NOT NULL REFERENCES product_variants(id),
    version INTEGER NOT NULL CHECK(version > 0),
    UNIQUE(variant_id, version)
) STRICT;

CREATE TABLE suppliers (
    id TEXT PRIMARY KEY CHECK(length(id) = 36),
    name TEXT NOT NULL
) STRICT;

CREATE TABLE purchases (
    id TEXT PRIMARY KEY CHECK(length(id) = 36),
    supplier_id TEXT NOT NULL REFERENCES suppliers(id),
    business_date TEXT NOT NULL,
    recorded_at TEXT NOT NULL,
    currency TEXT NOT NULL CHECK(length(currency) = 3)
) STRICT;

CREATE TABLE purchase_items (
    id TEXT PRIMARY KEY CHECK(length(id) = 36),
    purchase_id TEXT NOT NULL REFERENCES purchases(id),
    inventory_item_id TEXT NOT NULL REFERENCES inventory_items(id),
    quantity_microunits INTEGER NOT NULL CHECK(quantity_microunits > 0),
    total_minor INTEGER NOT NULL CHECK(total_minor >= 0)
) STRICT;

CREATE TABLE cafe_tables (
    id TEXT PRIMARY KEY CHECK(length(id) = 36),
    label TEXT NOT NULL UNIQUE
) STRICT;

CREATE TABLE cash_registers (
    id TEXT PRIMARY KEY CHECK(length(id) = 36),
    name TEXT NOT NULL UNIQUE
) STRICT;

CREATE TABLE shifts (
    id TEXT PRIMARY KEY CHECK(length(id) = 36),
    register_id TEXT NOT NULL REFERENCES cash_registers(id),
    opened_by TEXT NOT NULL REFERENCES users(id),
    business_date TEXT NOT NULL,
    opened_at TEXT NOT NULL,
    closed_at TEXT
) STRICT;

CREATE TABLE orders (
    id TEXT PRIMARY KEY CHECK(length(id) = 36),
    table_id TEXT REFERENCES cafe_tables(id),
    shift_id TEXT REFERENCES shifts(id),
    opened_at TEXT NOT NULL,
    note TEXT
) STRICT;

CREATE TABLE order_items (
    id TEXT PRIMARY KEY CHECK(length(id) = 36),
    order_id TEXT NOT NULL REFERENCES orders(id),
    variant_id TEXT NOT NULL REFERENCES product_variants(id),
    quantity_microunits INTEGER NOT NULL CHECK(quantity_microunits > 0),
    unit_price_minor INTEGER NOT NULL CHECK(unit_price_minor >= 0)
) STRICT;

CREATE TABLE invoices (
    id TEXT PRIMARY KEY CHECK(length(id) = 36),
    order_id TEXT REFERENCES orders(id),
    reversal_of TEXT REFERENCES invoices(id),
    business_date TEXT NOT NULL,
    issued_at TEXT NOT NULL,
    currency TEXT NOT NULL CHECK(length(currency) = 3),
    total_minor INTEGER NOT NULL
) STRICT;

CREATE TABLE invoice_items (
    id TEXT PRIMARY KEY CHECK(length(id) = 36),
    invoice_id TEXT NOT NULL REFERENCES invoices(id),
    variant_id TEXT REFERENCES product_variants(id),
    name_snapshot TEXT NOT NULL,
    unit_snapshot TEXT,
    quantity_microunits INTEGER NOT NULL CHECK(quantity_microunits > 0),
    unit_price_minor INTEGER NOT NULL,
    total_minor INTEGER NOT NULL,
    historical_cost_minor INTEGER
) STRICT;

CREATE TABLE payments (
    id TEXT PRIMARY KEY CHECK(length(id) = 36),
    invoice_id TEXT NOT NULL REFERENCES invoices(id),
    amount_minor INTEGER NOT NULL CHECK(amount_minor <> 0),
    method TEXT NOT NULL,
    received_at TEXT NOT NULL
) STRICT;

CREATE TABLE cash_register_transactions (
    id TEXT PRIMARY KEY CHECK(length(id) = 36),
    shift_id TEXT NOT NULL REFERENCES shifts(id),
    payment_id TEXT REFERENCES payments(id),
    amount_minor INTEGER NOT NULL CHECK(amount_minor <> 0),
    recorded_at TEXT NOT NULL
) STRICT;

CREATE TABLE inventory_transactions (
    id TEXT PRIMARY KEY CHECK(length(id) = 36),
    inventory_item_id TEXT NOT NULL REFERENCES inventory_items(id),
    purchase_item_id TEXT REFERENCES purchase_items(id),
    invoice_item_id TEXT REFERENCES invoice_items(id),
    quantity_delta_microunits INTEGER NOT NULL CHECK(quantity_delta_microunits <> 0),
    reason TEXT NOT NULL,
    recorded_at TEXT NOT NULL
) STRICT;

CREATE TABLE expense_categories (
    id TEXT PRIMARY KEY CHECK(length(id) = 36),
    name TEXT NOT NULL UNIQUE
) STRICT;

CREATE TABLE expenses (
    id TEXT PRIMARY KEY CHECK(length(id) = 36),
    category_id TEXT REFERENCES expense_categories(id),
    name TEXT NOT NULL,
    business_date TEXT NOT NULL,
    recorded_at TEXT NOT NULL,
    currency TEXT NOT NULL CHECK(length(currency) = 3),
    amount_minor INTEGER NOT NULL CHECK(amount_minor <> 0)
) STRICT;

CREATE TABLE permissions (code TEXT PRIMARY KEY) STRICT;

CREATE TABLE user_roles (
    user_id TEXT NOT NULL REFERENCES users(id),
    role_id TEXT NOT NULL REFERENCES roles(id),
    PRIMARY KEY (user_id, role_id)
) WITHOUT ROWID, STRICT;

CREATE TABLE role_permissions (
    role_id TEXT NOT NULL REFERENCES roles(id),
    permission TEXT NOT NULL REFERENCES permissions(code),
    PRIMARY KEY (role_id, permission)
) WITHOUT ROWID, STRICT;

CREATE TABLE application_settings (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    currency TEXT NOT NULL DEFAULT 'EGP' CHECK (length(currency) = 3),
    inactivity_seconds INTEGER NOT NULL DEFAULT 300 CHECK (inactivity_seconds BETWEEN 0 AND 86400)
) STRICT;
INSERT INTO application_settings (id) VALUES (1);

CREATE TABLE recipe_ingredients (
    recipe_id TEXT NOT NULL REFERENCES recipes(id),
    inventory_item_id TEXT NOT NULL REFERENCES inventory_items(id),
    quantity_microunits INTEGER NOT NULL CHECK(quantity_microunits > 0),
    PRIMARY KEY (recipe_id, inventory_item_id)
) WITHOUT ROWID, STRICT;

CREATE INDEX user_roles_by_role ON user_roles(role_id);
CREATE INDEX audit_events_by_time ON audit_events(recorded_at);
CREATE INDEX purchase_items_by_purchase ON purchase_items(purchase_id);
CREATE INDEX order_items_by_order ON order_items(order_id);
CREATE INDEX invoices_by_business_date ON invoices(business_date);
CREATE INDEX invoice_items_by_invoice ON invoice_items(invoice_id);
CREATE INDEX payments_by_invoice ON payments(invoice_id);
CREATE INDEX register_transactions_by_shift ON cash_register_transactions(shift_id);
CREATE INDEX inventory_transactions_by_item ON inventory_transactions(inventory_item_id, recorded_at);
CREATE INDEX expenses_by_business_date ON expenses(business_date);
