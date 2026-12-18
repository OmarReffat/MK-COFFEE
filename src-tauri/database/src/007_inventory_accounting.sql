-- Quantities are stored as millionths of the smallest configured unit.
ALTER TABLE inventory_items ADD COLUMN discrete INTEGER NOT NULL DEFAULT 1 CHECK(discrete IN (0,1));
CREATE TABLE stock_units (
    id TEXT PRIMARY KEY CHECK(length(id) = 36),
    inventory_item_id TEXT NOT NULL REFERENCES inventory_items(id),
    name TEXT NOT NULL,
    parent_id TEXT REFERENCES stock_units(id),
    parent_count INTEGER NOT NULL CHECK(parent_count BETWEEN 1 AND 1000000),
    base_factor INTEGER NOT NULL CHECK(base_factor BETWEEN 1 AND 1000000),
    UNIQUE(inventory_item_id, name),
    CHECK((parent_id IS NULL AND parent_count = 1 AND base_factor = 1) OR
          (parent_id IS NOT NULL AND parent_count > 1 AND base_factor > 1))
) STRICT;
CREATE UNIQUE INDEX stock_units_base ON stock_units(inventory_item_id) WHERE parent_id IS NULL;
INSERT INTO stock_units (id, inventory_item_id, name, parent_id, parent_count, base_factor)
SELECT inventory_items.id, inventory_items.id, units.name, NULL, 1, 1
FROM inventory_items JOIN units ON units.id = inventory_items.unit_id;

ALTER TABLE inventory_transactions ADD COLUMN value_delta_minor INTEGER NOT NULL DEFAULT 0;
ALTER TABLE purchase_items ADD COLUMN pack_name TEXT;
ALTER TABLE purchase_items ADD COLUMN pack_quantity_microunits INTEGER;
ALTER TABLE product_variants ADD COLUMN auto_deduct INTEGER NOT NULL DEFAULT 0 CHECK(auto_deduct IN (0,1));
ALTER TABLE product_variants ADD COLUMN manual_cost_minor INTEGER NOT NULL DEFAULT 0 CHECK(manual_cost_minor >= 0);
ALTER TABLE product_variants ADD COLUMN extra_cost_minor INTEGER NOT NULL DEFAULT 0 CHECK(extra_cost_minor >= 0);
ALTER TABLE invoice_items ADD COLUMN cost_estimated INTEGER NOT NULL DEFAULT 1 CHECK(cost_estimated IN (0,1));
CREATE INDEX stock_units_by_item ON stock_units(inventory_item_id);
CREATE UNIQUE INDEX invoice_single_reversal ON invoices(reversal_of) WHERE reversal_of IS NOT NULL;

INSERT INTO permissions (code) VALUES ('pos.refund');
INSERT INTO role_permissions (role_id, permission)
SELECT id, 'pos.refund' FROM roles WHERE code IN ('owner', 'manager');
