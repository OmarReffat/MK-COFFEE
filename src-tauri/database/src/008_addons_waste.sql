-- Existing inventory items remain ordinary materials until explicitly enabled.
ALTER TABLE inventory_items ADD COLUMN is_addon INTEGER NOT NULL DEFAULT 0 CHECK(is_addon IN (0,1));
ALTER TABLE inventory_items ADD COLUMN addon_portion_micros INTEGER NOT NULL DEFAULT 0 CHECK(addon_portion_micros >= 0);
ALTER TABLE inventory_items ADD COLUMN addon_price_minor INTEGER NOT NULL DEFAULT 0 CHECK(addon_price_minor >= 0);
ALTER TABLE inventory_items ADD COLUMN addon_auto_deduct INTEGER NOT NULL DEFAULT 0 CHECK(addon_auto_deduct IN (0,1));

-- Add-ons reference the inventory item directly, never a duplicate product.
CREATE TABLE order_addons (
    id TEXT PRIMARY KEY CHECK(length(id) = 36),
    order_id TEXT NOT NULL REFERENCES orders(id),
    inventory_item_id TEXT NOT NULL REFERENCES inventory_items(id),
    portions INTEGER NOT NULL CHECK(portions > 0),
    portion_micros INTEGER NOT NULL CHECK(portion_micros > 0),
    unit_price_minor INTEGER NOT NULL CHECK(unit_price_minor >= 0)
) STRICT;
ALTER TABLE invoice_items ADD COLUMN addon_inventory_item_id TEXT REFERENCES inventory_items(id);
ALTER TABLE invoice_items ADD COLUMN addon_portion_micros INTEGER CHECK(addon_portion_micros > 0);

CREATE TABLE stock_waste (
    id TEXT PRIMARY KEY CHECK(length(id) = 36),
    movement_id TEXT NOT NULL UNIQUE REFERENCES inventory_transactions(id),
    inventory_item_id TEXT NOT NULL REFERENCES inventory_items(id),
    actor_id TEXT NOT NULL REFERENCES users(id),
    actor_name TEXT NOT NULL,
    business_date TEXT NOT NULL,
    reason TEXT NOT NULL,
    material_name TEXT NOT NULL,
    pack_name TEXT NOT NULL,
    pack_quantity_micros INTEGER NOT NULL CHECK(pack_quantity_micros > 0),
    cost_minor INTEGER NOT NULL CHECK(cost_minor >= 0),
    recorded_at TEXT NOT NULL
) STRICT;
CREATE INDEX stock_waste_by_date ON stock_waste(business_date, recorded_at);
