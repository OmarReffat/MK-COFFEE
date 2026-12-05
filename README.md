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
