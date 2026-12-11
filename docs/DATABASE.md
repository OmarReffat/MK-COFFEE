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

## Schema version 7

The migration adds unit sale metadata, catalog image payloads, order state and revisions, and receipt snapshots. Tests verify the single-open-order constraint and atomic invoice/payment writes. Invoices and payments use unique partial indexes for the POS lifecycle. The migration preserves pre-POS orders and payment rows with their existing foreign keys. It enables zero-value payments for numbered POS invoices when the authorized discount covers the full amount.

Archives from schema 5, 6 and 7 remain compatible with the version 1 container. Older schemas are validated against their own definitions and migrated on the staging copy. Prices, order snapshots, invoice numbering, and images are included in backups. Data and backups remain plaintext pending Phase 09.

## Schema versions 8 and 9

Version 8 adds product type, physical balance, minimum balance, inventory movement metadata and unit or gram snapshots on sale lines. Existing products default to Regular with no new stock. The open orders identify current reservations. The inventory ledger's unique operation references protect adjustment, deduction and reversal records from replay.

Version 9 adds invoice states and immutable administrative events. Active sales totals exclude cancelled and deleted invoices. Deleted invoices occupy their original numbers. Historical invoices without sale-ledger movements have nothing to return to stock. Backup containers remain plaintext and support database schemas 5 through 9. Older snapshots are verified using their matching schema before staged migration.

## Schema 10

Inventory categories, item names and base units, package sizes, average unit costs, and POS extras extend existing inventory records. The `open_stock_requirements` view combines persisted order lines, ingredient snapshots and extras without a second stock balance. Inventory movements retain the linked purchase or invoice line and the actor. New invoices snapshot category, discounted revenue and checkout cost per line. Historical invoice cost and recipe data are never synthesized.

Paid purchases and expenses retain cancellations and actors. Expense corrections link the replacement and cancelled expense. Cash events record opening cash, adjustments, a daily physical count, and actual cash refunds. Backup export snapshots these tables with existing data. Earlier schemas are validated before the restored copy migrates.

## Schema 11

Cash closings retain the expected balance at the instant the count was recorded. Later transactions carry forward from the counted value and the closing variance stays auditable.

## Phase 04.1 schema upgrades

Migration 012 retains the original direct stock relationships through the `product_stock_links` view. A product can link to a shared inventory ID while all reservations and movements continue to use that ID. Reconciliation retains prior movements under their historical IDs and records the counted quantity as an adjustment. Catalog archives retain references used by historical records.

Migration 013 adds monthly-account settings, an optional billed user on invoices, and idempotent settlement records. Monthly checkout snapshots integer cost amounts and uses normal stock consumption in the same transaction. Monthly invoice totals and settlement totals are kept separate from retail turnover. The previous balance carries forward into each statement.
