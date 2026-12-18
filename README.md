# MK COFFEE

MK COFFEE is an offline-first point of sale and inventory application for Windows and Android. Phase 01 establishes the Arabic RTL application shell. The application implements tables, local authentication, and an inventory/accounting checkpoint with a cash checkout, catalog, nested stock units, purchasing, expenses, and reports. Full table-order lifecycle and shifts remain planned.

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

## Client handover

Version 0.2.0 is the release candidate. See the [Arabic installation and acceptance guide](docs/CLIENT_HANDOVER.md) for configuration, verified build artifacts, signing and outstanding production gates.
