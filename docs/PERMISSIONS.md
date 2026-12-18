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

## Inventory and accounting checkpoint

`inventory.read` views units and balances; `inventory.adjust` creates materials/packages and posts opening/manual issues. Purchase and expense mutations require their existing management grants. Catalog prices and deduction mode are readable by product readers, while recipe and cost editing require `products.manage`. Checkout requires `pos.sell`; the new `pos.refund` is granted to owners and managers and requires POS access. Sales reports require `reports.sales.read`; profit/cost/cash-flow figures additionally require `reports.profit.read`. All checks occur in Rust.

Schema 8 configuration of sale add-ons requires inventory read + adjustment + product management. The cashier's POS grant lists only enabled add-on sale information (no inventory balance or cost). Waste posting requires inventory read and adjustment; waste records require inventory read. Aggregate profit including waste and add-on cost remains restricted by the existing profit grant.
