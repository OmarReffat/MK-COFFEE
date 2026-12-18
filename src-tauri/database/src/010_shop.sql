CREATE TABLE inventory_categories (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    translated_name TEXT,
    active INTEGER NOT NULL DEFAULT 1 CHECK(active IN (0,1))
) STRICT;
INSERT INTO inventory_categories(id,name,translated_name) VALUES
('fridge','مشروبات الثلاجة','Refrigerator drinks'),('water','المياه المعبأة','Bottled water'),
('ingredients','مكونات المشروبات','Drink ingredients'),('dairy','السكر والألبان','Sugar and dairy'),
('supplies','الأكواب والمستهلكات','Cups and consumables'),('beans','البن','Coffee beans');
INSERT INTO units(id,symbol,name) VALUES
('c2c312dc-1dd0-44e6-92ab-b25d229ba601','bottle','Bottle'),
('c2c312dc-1dd0-44e6-92ab-b25d229ba602','can','Can'),
('c2c312dc-1dd0-44e6-92ab-b25d229ba603','sachet','Sachet'),
('c2c312dc-1dd0-44e6-92ab-b25d229ba604','tea_bag','Tea bag'),
('c2c312dc-1dd0-44e6-92ab-b25d229ba605','ml','Milliliter') ON CONFLICT(symbol) DO NOTHING;
ALTER TABLE inventory_items ADD COLUMN category_id TEXT REFERENCES inventory_categories(id);
ALTER TABLE inventory_items ADD COLUMN translated_name TEXT;
ALTER TABLE inventory_items ADD COLUMN notes TEXT NOT NULL DEFAULT '';
ALTER TABLE inventory_items ADD COLUMN active INTEGER NOT NULL DEFAULT 1 CHECK(active IN (0,1));
ALTER TABLE inventory_items ADD COLUMN average_cost_micro INTEGER CHECK(average_cost_micro>=0);
ALTER TABLE inventory_items ADD COLUMN package_size INTEGER NOT NULL DEFAULT 1 CHECK(package_size BETWEEN 1 AND 1000000);
UPDATE inventory_items SET category_id='beans' WHERE product_id IN (SELECT id FROM products WHERE product_type='weight');
ALTER TABLE inventory_items ADD COLUMN optional_extra INTEGER NOT NULL DEFAULT 0 CHECK(optional_extra IN (0,1));
ALTER TABLE inventory_transactions ADD COLUMN direct_sale INTEGER NOT NULL DEFAULT 1 CHECK(direct_sale IN (0,1));
ALTER TABLE inventory_transactions ADD COLUMN cost_per_unit_micro INTEGER CHECK(cost_per_unit_micro>=0);
ALTER TABLE inventory_transactions ADD COLUMN cost_minor INTEGER CHECK(cost_minor>=0);
ALTER TABLE invoice_items ADD COLUMN category_snapshot TEXT;
ALTER TABLE invoice_items ADD COLUMN checkout_net_minor INTEGER CHECK(checkout_net_minor>=0);
ALTER TABLE invoice_items ADD COLUMN checkout_cost_minor INTEGER CHECK(checkout_cost_minor>=0);
CREATE TABLE product_ingredients (
    product_id TEXT NOT NULL REFERENCES products(id),
    item_id TEXT NOT NULL REFERENCES inventory_items(id),
    condition TEXT NOT NULL CHECK(condition IN ('always','dine_in','takeaway')),
    quantity INTEGER NOT NULL CHECK(quantity BETWEEN 1 AND 1000000),
    PRIMARY KEY(product_id,item_id,condition)
) STRICT;
CREATE TABLE order_ingredients (
    line_id TEXT NOT NULL REFERENCES order_items(id) ON DELETE CASCADE,
    item_id TEXT NOT NULL REFERENCES inventory_items(id),
    condition TEXT NOT NULL CHECK(condition IN ('always','dine_in','takeaway')),
    quantity INTEGER NOT NULL CHECK(quantity BETWEEN 1 AND 1000000),
    PRIMARY KEY(line_id,item_id,condition)
) STRICT;
CREATE TABLE order_extras (
    order_id TEXT NOT NULL REFERENCES orders(id),
    item_id TEXT NOT NULL REFERENCES inventory_items(id),
    quantity INTEGER NOT NULL CHECK(quantity BETWEEN 1 AND 10000),
    PRIMARY KEY(order_id,item_id)
) STRICT;
CREATE VIEW open_stock_requirements AS
SELECT o.id AS order_id, l.id AS line_id, s.id AS item_id, l.quantity_microunits/1000000 AS quantity, 1 AS direct
FROM orders o JOIN order_items l ON l.order_id=o.id
JOIN product_variants v ON v.id=l.variant_id JOIN inventory_items s ON s.product_id=v.product_id
WHERE o.status='open'
UNION ALL
SELECT o.id,l.id,i.item_id,i.quantity*(l.quantity_microunits/1000000),0
FROM order_ingredients i JOIN order_items l ON l.id=i.line_id JOIN orders o ON o.id=l.order_id
WHERE o.status='open' AND (i.condition='always' OR (i.condition='takeaway' AND o.table_id IS NULL)
    OR (i.condition='dine_in' AND o.table_id IS NOT NULL))
UNION ALL
SELECT o.id,(SELECT id FROM order_items WHERE order_id=o.id ORDER BY rowid LIMIT 1),e.item_id,e.quantity,0
FROM order_extras e JOIN orders o ON o.id=e.order_id WHERE o.status='open';
CREATE INDEX order_ingredients_by_item ON order_ingredients(item_id);
ALTER TABLE purchases ADD COLUMN reference TEXT NOT NULL DEFAULT '';
ALTER TABLE purchases ADD COLUMN method TEXT CHECK(method IN ('cash','card','electronic'));
ALTER TABLE purchases ADD COLUMN notes TEXT NOT NULL DEFAULT '';
ALTER TABLE purchases ADD COLUMN actor_id TEXT REFERENCES users(id);
ALTER TABLE purchases ADD COLUMN cancelled_at TEXT;
ALTER TABLE purchases ADD COLUMN cancellation_reason TEXT;
ALTER TABLE purchases ADD COLUMN cancelled_by TEXT REFERENCES users(id);
ALTER TABLE purchase_items ADD COLUMN package_unit TEXT;
ALTER TABLE purchase_items ADD COLUMN packages INTEGER;
ALTER TABLE purchase_items ADD COLUMN package_size INTEGER;
ALTER TABLE purchase_items ADD COLUMN item_name TEXT;
ALTER TABLE purchase_items ADD COLUMN prior_cost_micro INTEGER;
ALTER TABLE expenses ADD COLUMN method TEXT CHECK(method IN ('cash','card','electronic'));
ALTER TABLE expenses ADD COLUMN description TEXT NOT NULL DEFAULT '';
ALTER TABLE expenses ADD COLUMN notes TEXT NOT NULL DEFAULT '';
ALTER TABLE expenses ADD COLUMN actor_id TEXT REFERENCES users(id);
ALTER TABLE expenses ADD COLUMN cancelled_at TEXT;
ALTER TABLE expenses ADD COLUMN cancellation_reason TEXT;
ALTER TABLE expenses ADD COLUMN cancelled_by TEXT REFERENCES users(id);
ALTER TABLE expenses ADD COLUMN replaces_id TEXT REFERENCES expenses(id);
CREATE UNIQUE INDEX expense_replacement ON expenses(replaces_id) WHERE replaces_id IS NOT NULL;
ALTER TABLE expense_categories ADD COLUMN translated_name TEXT;
ALTER TABLE expense_categories ADD COLUMN active INTEGER NOT NULL DEFAULT 1 CHECK(active IN (0,1));
INSERT INTO expense_categories(id,name,translated_name) VALUES
('7b1408f1-a8b5-4b0a-a2ef-457a10d01201','الإيجار','Rent'),('7b1408f1-a8b5-4b0a-a2ef-457a10d01202','الكهرباء','Electricity'),('7b1408f1-a8b5-4b0a-a2ef-457a10d01203','المياه','Water'),
('7b1408f1-a8b5-4b0a-a2ef-457a10d01204','الإنترنت','Internet'),('7b1408f1-a8b5-4b0a-a2ef-457a10d01205','الرواتب','Salaries'),('7b1408f1-a8b5-4b0a-a2ef-457a10d01206','المواصلات','Transportation'),
('7b1408f1-a8b5-4b0a-a2ef-457a10d01207','الصيانة','Maintenance'),('7b1408f1-a8b5-4b0a-a2ef-457a10d01208','النظافة','Cleaning'),('7b1408f1-a8b5-4b0a-a2ef-457a10d01209','أخرى','Other expenses')
ON CONFLICT(name) DO NOTHING;
CREATE TABLE shop_cash_events (
    id TEXT PRIMARY KEY,
    business_date TEXT NOT NULL,
    kind TEXT NOT NULL CHECK(kind IN ('opening','addition','withdrawal','closing','refund')),
    amount_minor INTEGER NOT NULL CHECK(amount_minor>=0),
    actor_id TEXT NOT NULL REFERENCES users(id),
    invoice_id TEXT UNIQUE REFERENCES invoices(id),
    reason TEXT NOT NULL,
    recorded_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
) STRICT;
CREATE UNIQUE INDEX shop_cash_day_boundary ON shop_cash_events(business_date,kind) WHERE kind IN ('opening','closing');
INSERT INTO permissions(code) VALUES ('cash.manage');
INSERT INTO role_permissions(role_id,permission) SELECT id,'cash.manage' FROM roles WHERE code='owner';
