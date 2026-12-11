# Architecture

## Application shell

The packaged frontend is the Vite production bundle embedded by Tauri. Vue Router uses hash navigation so a reload resolves within the embedded entry document. Route metadata drives the desktop sidebar, mobile menu, home links, and section pages. The root document sets Arabic and RTL. Layout uses logical direction, the locally bundled Cairo font, and Lucide icons compiled into the app. Theme tokens come from the legacy reference.

Arabic and English message tables share one typed lookup. Arabic and RTL are the boot defaults. Locale changes can set language and direction centrally, including the page title. A persisted language preference or language picker can be added with Settings. POS and inventory opt into full-width content through route metadata.

Pinia holds a transient diagnostic containing only a stable error code and a fixed source. Vue, navigation, global errors, and unhandled rejections map to localized messages. Raw exception values, stacks, URLs, input values, and other dynamic details stay out of state and logs.

## Production WebView boundary

The CSP confines scripts, fonts, and styles to the packaged origin, allows local and data images, and limits connection requests to Tauri-local IPC. The app exposes scoped authentication, administration, backup, and legacy import commands and grants no remote capabilities, shell or filesystem permissions, nor a scoped asset protocol. The debug APK enables WebView inspection for testing. Keep it out of production distribution.

For Phase 02, register named Rust commands for the local main WebView and explicitly scope any Tauri permissions to the commands and window that need them. Keep public commands few and validate arguments and unlock state on the Rust side. Verify actual IPC transport on both platforms. If fetch-based IPC requires a CSP change, permit only Tauri's local IPC origins, such as `ipc:` and `http://ipc.localhost` as appropriate to the configured transport and scheme. Keep external origins and wildcard access disabled. Keep the database path and OS key APIs in Rust and avoid frontend filesystem, process, or shell grants.

## Database boundary

Rust owns app-private persistence using bundled SQLite. The connection module controls database opening, migration, and write transactions. Future repositories use that boundary independently of the storage format and platform. Tauri schedules initialization on a blocking worker. The capability grants typed application commands to the local main WebView. The native document picker returns only the explicitly selected handle.

Phase 02 deliberately uses plaintext SQLite. Filesystem access can bypass application authorization. Password hashing remains required for the authentication milestone. Existing encrypted, unidentified, and corrupt files are never silently reset. See the [database design](DATABASE.md) and [future encryption migration](FUTURE_ENCRYPTION.md).

## Table configuration

Schema 6 adds stable unique table numbers, active and out-of-service flags, timestamps and an order reference index to the existing `cafe_tables` table. Migration assigns existing records deterministic numbers in label order and preserves their IDs, labels, and order links. New app-private databases receive eight default records before the staged file is published. Upgrades and restore preserve the source configuration. The native `table_action` command uses the current authorized session and returns the ordered table snapshot after each successful transaction.

The existing `tables.manage` grant covers visibility and operational service changes. Owners and managers also receive `tables.configure`. Rust blocks deletion where an order references the table. Deactivation preserves records and their previous service flag. Future POS should derive occupancy from active orders and enforce service availability when opening an order. Staged legacy records stay outside live table and order data.

The snapshot container remains version 1. Schema 5 archives are accepted after validation against the original schema and migrated on the staged copy. Schema 6 archives contain table records and are intended for schema 6-capable apps. Encryption at rest for both live data and backups remains an outstanding production security requirement.

## Local sales

The catalog stores unit-based products and categories in the existing tables. A dedicated variant distinguishes each-sale products from future weight-based variants. Management adds optional English names, costs, and embedded PNG or JPEG images up to 512 KiB and 1024 pixels per side. Rust decodes and validates the images before storing them. The authorized read response omits costs and hides inactive products and categories.

The first accepted line creates an open order. An empty workspace does not reserve a table. Every mutation checks the order revision within a serialized write transaction. An unpaid order with every line removed stays open until an authorized cancellation or a successful payment after items are added back. The partial unique index permits one open order per table. Occupancy reflects that order state and blocks service withdrawal, deactivation, and deletion. A persisted cancellation records the reason, actor and time.

Rust calculates totals in EGP minor units. Percentage discounts use basis points and round half up to the nearest piastre. Fixed discounts are bounded by the subtotal. Cash change is received minus due. Card and electronic methods record local labels without external processing. Checkout writes the invoice and its lines, records one payment, closes the order, and frees the table in one transaction. A replay by order ID returns the existing invoice. No shift is created or required.

Invoice numbers increment from the highest retained POS invoice number in that database. Restored snapshots continue their sequence. Independent databases and a rollback to an earlier backup can reuse numbers that exist outside the restored database. Invoice rows snapshot cashier identity and table labels, while invoice lines retain their names and prices independently of catalog edits. Receipt history exposes numbered POS invoices. Earlier or staged records are preserved without assigning them numbers or bringing them into live sales.

The cashier uses `pos.sell` and `invoices.read` for sales and receipt history. Catalog changes use `products.manage`. Owners and managers receive `pos.discount` and `pos.cancel`. The native command boundary verifies the grants and current session. The inventory clerk has catalog read access and no sales or invoice grant by default.

Windows invokes WebView2's print dialog. Android passes the offline receipt WebView to Android PrintManager. Driver or print service availability controls the printer list and available paper sizes. PDF is available through the system print destination when provided. The app offers 58 mm and 80 mm layouts and has no direct thermal printer connection. Closing the dialog leaves the completed sale intact.

## Direct stock and weighed sales

Tracked products use the existing inventory entities and ledger. Physical balances and movement quantities are integers in the item's base unit, either a count or grams. Open order lines provide persisted reservations, and available stock equals physical stock minus reservations. SQLite serializes requests so an overselling attempt rolls back the order change. Checkout adds stock deductions to the same transaction as payment, invoice creation and order completion. Weight pricing multiplies grams by minor units per kilogram and rounds half up when dividing by 1000. Product and price snapshots continue to drive historical receipts.

Stock additions and absolute balance adjustments require `inventory.adjust` and a reason. Quantity already reserved by an open order limits downward adjustments. Products with stock or linked history cannot be converted unsafely. Recipe and ingredient stock remains manual.

## Invoice administration

The native boundary requires both `invoices.admin` and actual Owner role membership. Each destructive operation requires the current Owner password and a reason. Cancel and soft delete both retain issued numbers, original invoice snapshots and payments. Net sales include only paid invoices. The first reversal records the financial effect, and later deletion of a cancelled invoice records zero additional financial reversal. Stock returns reference and restore an actual original sale deduction at most once. No electronic payment refund is performed.

## Demo profile

A demo profile uses a temporary SQLite directory and its own native authenticated session. The Owner password gates entry and removal. The application launches into production by default. Closing the demo releases its database only after any in-flight references are dropped. Production backup and staged import commands reject demo sessions. An abrupt process termination can leave a temporary demo directory containing example data, which the app does not reopen on startup.

## Phase 04 shop operations

The native shop service uses the existing SQLite connection, permission checks, and inventory ledger. Products and internal supplies can reference the same stock record. Open order requirements combine direct product quantities, snapshotted product ingredients, and explicit optional consumables. Moving an order between takeaway and a table changes its conditional reservations in one revision-checked transaction. Checkout writes consumption, payment, invoice and cost snapshots in the same transaction.

Purchases are paid records with immutable package conversion and original cost snapshots. Weighted-average base unit costs use millionths of a piastre and integer half-up rounding. Unknown opening-stock cost stays unknown when blended with priced stock. Paid sales use available component costs, or the manual estimated product cost as a complete fallback. Uncosted lines and losses keep the relevant profit figures unavailable. Product profit allocates the invoice discount to each line by cumulative proportional rounding, so the allocated amounts sum to the original discount.

Cash summaries retain original cash receipts after an accounting-only invoice cancellation. An Owner can record the actual return of cash as a separate event. Paid purchase and expense cancellations reverse these ledger effects on the cancellation business date. A daily closing becomes the next day's actual opening anchor. Reports use local business dates and show live counts separately.
