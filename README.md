# MK COFFEE

MK COFFEE is an offline-first point of sale and inventory application for Windows and Android. Phase 01 establishes the Arabic RTL application shell. POS, tables, inventory, products, purchasing, expenses, reporting, and settings routes display their implementation status.

## Develop locally

Use Node.js 24 and npm:

```sh
npm ci
npm run dev
```

Open `http://localhost:1420`. Run `npm run lint`, `npm run typecheck`, `npm test`, and `npm run build` to validate the frontend.

- [Engineering rules](AGENTS.md)
- [Implementation status](docs/IMPLEMENTATION_STATUS.md)
- [Architecture and local persistence](docs/ARCHITECTURE.md)
- [Windows and Android build guide](docs/BUILD_GUIDE.md)
- [Roadmap](docs/ROADMAP.md)

Phase 02 uses bundled, unencrypted SQLite. It adds owner setup, local authentication, user management, portable backups and staged legacy import. See the [database design](docs/DATABASE.md), [recovery guide](docs/RECOVERY_GUIDE.md), and [test report](docs/PHASE_02_TEST_REPORT.md).

The original business reference is tracked under the literal filename `MK%20COFFEE.html`. It is separate from the Vite entry point and contains its own legacy dependencies.

## Tables management

New installations start with eight tables. From **Tables**, cashiers can update service status, while owners and managers can configure the table list and deactivate unavailable tables. Tables with order history can be deactivated. They remain linked to their historical orders. The occupied count will use active POS orders when that workflow is implemented.

Tables are stored in local SQLite and included in portable backups. Database and backup encryption remain outstanding. See the [architecture](docs/ARCHITECTURE.md) and [implementation status](docs/IMPLEMENTATION_STATUS.md).

## POS and invoices

Create categories and unit-based products in **Products**. Select a table or takeaway to start an order. Changes persist from the first accepted item, and **Open orders** reopens unpaid orders. Checkout records payment locally and opens an immutable receipt. **Invoices** supports lookup, filtering, and reprinting. Select the thermal width and choose a printer or PDF destination from the system print dialog.

See the [architecture](docs/ARCHITECTURE.md) for permissions, numbering, rounding, backup compatibility, and system printing requirements.

## Inventory and invoice administration

Products can be Regular, Stock-tracked, or Weight-based. Stock quantities are reserved by open orders and deducted on successful checkout. Coffee Beans uses the shared catalog and supports price per kilogram with integer-gram quantities. The Owner can cancel or soft-delete issued invoices after reauthentication, and can return quantities linked to the original stock deductions.

Use **Demo data management** in Settings to open or remove the separate temporary demo database. Sign in to the demo profile as `demo` with the Owner password used to open it if the demo session is signed out. Removing the demo returns you to production sign-in.

## Shop operations

Create inventory items and package conversions in **Inventory**, then record paid stock purchases from **Purchases**. For prepared drinks, open **Ingredients and consumables** on the product card and choose when each ingredient is consumed. **Expenses** tracks operating spending. The home dashboard and **Reports** show sales, stock alerts, cash and profit for a selected period. Cash refund confirmation is separate from an accounting reversal. Use the isolated demo profile to try the workflow with sample records.
