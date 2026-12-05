# Phase 02 test report

## Local execution

- Bundled SQLite reports version 3.54.1 through rusqlite 0.43 and libsqlite3-sys 0.40.
- Database tests cover staged initialization, reopen and persistence, writes, rollback, foreign keys, fixed-point values, migrations and failure, inaccessible and unrecognized files, authentication, throttling, roles, sessions, backup validation and restore, legacy validation and import.
- Five Vitest tests, TypeScript checking, ESLint, Vite production build and offline Chromium smoke passed. The browser smoke uses a synthetic IPC fixture for the authenticated layout. It does not verify the Tauri bridge.
- The portability fixture round-tripped on Linux and verified restored login and historical values. These local results are same-platform only.

## Hosted verification

The workflow runs Windows native Rust tests, packages the Windows installer and Android APKs, verifies Android signatures and alignment, and exercises application startup and authentication on the hosted Windows desktop and Android emulator. Dedicated fixture jobs transfer synthetic backups between Windows and the Android emulator, verify login and equivalent logical records, and print Argon2id timings. The transfer uses the same Rust engine as the packaged app. It does not exercise the operating system's save and open file dialogs.

Review the Phase 02 implementation status for the results on the tested revision. Physical devices, clean Windows installer execution, dialog integration, and power-loss recovery must be tested independently. Automatic backups and retention are deferred.
