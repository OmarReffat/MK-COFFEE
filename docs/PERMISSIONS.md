# Roles and permissions

Rust validates the current account, session revision, inactivity expiry, and effective permissions within the same database transaction as an administrative operation. Frontend navigation uses the returned grants for presentation. Client requests cannot supply authoritative permission claims.

| Role | Default grants |
| --- | --- |
| Owner | All seeded grants, including users, roles, settings, backup and restore, legacy import, and audit |
| Manager | Catalog, inventory, purchasing, POS, tables, expenses, and sales reports |
| Cashier | Product viewing, POS, and tables |
| Inventory clerk | Product viewing, stock operations, and purchasing |

The seeded catalog is in migration 004. The Settings page lets authorized owners assign multiple supported roles, create and edit accounts, activate or disable users, and reset employee passwords. The last active owner cannot be disabled or demoted. Updating account or role assignments increments the account security revision, so existing sessions are rejected at their next native check. An owner changes their own password through the current-password workflow. Editing the permission definitions is deferred.

Audit events use fixed action identifiers and minimal actor and entity IDs. Passwords, hashes, and user-entered text are excluded. Declared permissions for future business workflows do not grant access to native functionality that has yet to be implemented.

## Shop management

Inventory and purchase operations use the existing inventory and purchase grants. Product ingredient mappings require product management. POS consumable entry requires selling permission and exposes eligible consumables without costs. Native purchase cancellation, expense correction and cancellation, invoice deletion, and cash operations explicitly require the Owner role. Sales-report and profit-report grants are checked separately. CSV actions check the corresponding read grant before and after the native save picker.

## Catalog archive and monthly accounts

Only an authenticated Owner can administer the catalog archive, reconcile duplicate inventory, or change and settle another user's monthly account. Catalog deletion and reconciliation also require the Owner's current password and a reason. POS monthly checkout requires POS access and individual authorization. Authenticated users can read their own account statement. Account visibility and charge authority are checked by the Rust backend.
