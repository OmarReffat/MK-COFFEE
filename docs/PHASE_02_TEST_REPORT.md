# Phase 02 test report

## Local execution

- Bundled SQLite reports version 3.54.1 through rusqlite 0.43 and libsqlite3-sys 0.40.
- Database tests cover staged initialization, reopen and persistence, writes, rollback, foreign keys, fixed-point values, migrations and failure, inaccessible and unrecognized files, authentication, throttling, roles, sessions, backup validation and restore, legacy validation and import.
- Five Vitest tests, TypeScript checking, ESLint, Vite production build and offline Chromium smoke passed. The browser smoke uses a synthetic IPC fixture for the authenticated layout. It does not verify the Tauri bridge.
- The portability fixture round-tripped on Linux and verified restored login and historical values. These local results are same-platform only.

## Hosted verification

The workflow runs Windows native Rust tests, packages the Windows installer and Android APKs, verifies Android signatures and alignment, and exercises application startup and authentication on the hosted Windows desktop and Android emulator. Dedicated fixture jobs transfer synthetic backups between Windows and the Android emulator, verify login and equivalent logical records, and print Argon2id timings. The transfer uses the same Rust engine as the packaged app. It does not exercise the operating system's save and open file dialogs.

Review the Phase 02 implementation status for the results on the tested revision. Physical devices, clean Windows installer execution, dialog integration, and power-loss recovery must be tested independently. Automatic backups and retention are deferred.

## Verified on revision 33efd08

All hosted jobs passed on workflow run 47536942782. The final code has 16 database tests and five frontend tests. Rust formatting and database Clippy, ESLint, TypeScript, npm audit, Vite production build, and offline Chromium smoke passed.

| Scenario | Result |
| --- | --- |
| Windows x64 | Release Rust database and security tests passed. NSIS packaging succeeded. The packaged executable launched, completed owner setup, and rendered and navigated through WebView2 with external proxy traffic blocked. |
| Android | Signed debug and unsigned release APKs built for ARM64 and x86-64. The debug signature and 16 KB APK and ELF alignment passed. The API 35 x86-64 emulator with WebView 124 installed the debug APK, created the owner, navigated with system Back, locked, and signed in while in airplane mode. |
| Windows to Android | Windows generated a synthetic backup. A native Android emulator fixture restored it, closed and reopened the database, authenticated with the restored account, and verified the invoice, historical cost, quantity, currency and date. |
| Android to Windows | The emulator created a synthetic backup. The Windows native fixture restored it and verified the same logical fields and restored login after reopening. |

The first cross-platform run exposed a Windows CRLF difference in SQLite schema text. The schema verifier now normalizes line endings while continuing to reject changes to schema definitions. A regression test exercises both cases. The original Windows test archive also restored locally after the fix.

Release fixture measurements for the Argon2id policy were 34 ms for Windows owner setup and 24 ms for Windows verification. On the Android emulator the measurements were 360 ms for owner setup and 228 ms for verification. Setup includes initialization and account creation. These are single synthetic observations and are not handset performance guarantees.

Outstanding verification includes clean NSIS installation, native document-picker export/import, power-loss testing, and physical Android hardware. Automatic backup retention and editable permission definitions are deferred.

- [Passing workflow](https://github.com/OmarReffat/MK-COFFEE/actions/runs/47536942782)
- [Windows installer](https://github.com/OmarReffat/MK-COFFEE/actions/runs/47536942782/artifacts/15940301875)
- [Signed Android debug APK](https://github.com/OmarReffat/MK-COFFEE/actions/runs/47536942782/artifacts/15939823290)
- [Unsigned Android release APK](https://github.com/OmarReffat/MK-COFFEE/actions/runs/47536942782/artifacts/15940072931)
