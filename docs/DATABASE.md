# Database foundation

The native database crate uses `rusqlite` with its `bundled` feature. The app resolves the platform-local data root through Tauri and opens `mkcoffee.db` beneath it. Windows uses the current user's local app data for `com.mkcoffee.pos`. Android uses the application-private data directory returned by the native activity. The generated Android manifest disables automatic backup and supplies cloud and device transfer exclusions.

Startup uses a blocking task and manages a single connection behind a mutex. Write transactions begin IMMEDIATE, commit on success, and roll back on error. Foreign keys are enabled, the busy timeout is five seconds, and synchronous durability is FULL. New databases use SQLite's default DELETE rollback journal. WAL is deferred until its backup and restore lifecycle is designed. Closing the last native database owner drops its connection and releases its resources.

First creation stages a migrated file in the target directory, flushes it, then publishes it without replacing an existing file. Unix directories and temporary database files use restrictive permissions. Windows relies on the user-local directory ACL. Existing files must have a SQLite header and the MK COFFEE application ID. The module rejects unfamiliar files, failed integrity checks, unavailable storage, and newer schema versions. It does not repair or overwrite them.

The database is unencrypted. Anyone with sufficient filesystem access can read or modify it outside the app. IPC never exposes SQL or the internal path. The schema and authentication checkpoints build on this boundary.

## Schema version 2

Users, roles, permissions, and their assignment tables establish local authorization. Settings, audit events, and backup history hold application metadata. Product variants have a unit and price independent of other variants. Versioned recipes and signed inventory movements reference inventory items. Suppliers and purchases own purchase lines. Cafe tables and shifts can be linked to orders. Invoices retain historical names, totals, unit prices and optional costs independently of catalog edits. They can link to a reversed invoice. Payments are associated with invoices and may link to register transactions. Expenses retain a separate business date and optional category.

Entity IDs are UUID strings. The schema checks length, and repositories must generate and validate UUIDs. UTC timestamps and local business dates are separate. EGP is the default currency. Values use integer minor units, and quantities use six decimal places in their associated unit. A quarter-unit is 250000 microunits. Boundary conversion must reject values that cannot be represented exactly. Rounding rules, accounting reversal semantics, and tender methods must be resolved in the relevant workflow before writes are enabled.

Each upgrade executes in one IMMEDIATE transaction. Version 1 creates the migration ledger. Version 2 creates domain tables. Each applied version updates the ledger and SQLite user version in the same transaction.

Version 3 introduces security revisions. Version 4 seeds the permission catalog and role grants. Version 5 adds legacy import metadata and staging records. Version 6 extends café tables with unique numbers, service and active flags, and timestamps. Eight default tables are inserted only when a new database is staged for first creation. An advisory OS lock in the private directory serializes app instances so a second instance cannot retain an open connection across restore.

## Schema 7 — Inventory and cost accounting

- An inventory item has a stable base unit; `stock_units` stores named packaging levels, parent unit, count and exact cumulative base factor. Existing inventory IDs become base pack IDs; no opening quantities or prices are invented. Pack definitions are append-only to preserve conversions.
- Quantities are integer millionths of base units; counted items reject fractional base units. Money is integer minor units. `inventory_transactions.value_delta_minor` records the value of each movement. Weighted average is used on issues; the final issue takes the remaining value.
- Purchase items snapshot the chosen package and quantity. Opening stock is a non-cash movement. Manual issues reduce stock and value but do not add a second expense to reports.
- Products default to manual stock consumption and estimated unit cost. The independent auto-deduction flag uses the latest ingredient recipe in base quantities and a separate additional-cost field. Checkouts atomically insert the cash payment, invoice snapshots and optional stock movements. The server validates prices and aggregate availability before writes.
- A cash reversal creates a dated negative invoice and payment, and restores original automatic movements at their original costs. It does not erase history. Profit reporting uses invoice cost snapshots, subtracts operating expenses once, and reports stock purchases separately in recorded cash flow. Unknown legacy costs are flagged; legacy staged JSON remains outside reports.

### Schema 8 — add-ons and waste

Inventory items optionally carry a sale-portion quantity in base microunits, price in minor units, and an independent default-off deduction toggle. There are no shadow products or separate stock balances. `order_addons` records selected portions, and `invoice_items` snapshots the material ID, quantity per portion, revenue and historical cost. Automatic consumption reserves the same remaining balance as a drink recipe; manual add-on costs are estimated from current weighted cost, or the last receipt when empty, and explicitly unknown when no receipt exists. Free add-ons are supported in a positive-total drink order. Refunds reverse only the original stock movements and original financial snapshot, regardless of subsequent configuration.

`stock_waste` records a linked inventory movement, recorded employee ID/name, date, pack quantity, material and unit snapshots, reason and cost. Waste is a noncash loss subtracted once from net profit; it is excluded from cost of sales and cash flow. Manual issues remain separate. Add-on revenue and cost are included in existing sales/COGS and reported as informational subsets, never added twice. Schema 7 and earlier supported snapshots migrate without creating add-ons or modifying old invoice values.
