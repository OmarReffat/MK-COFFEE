# MK COFFEE implementation status

## Phase 01 — Project foundation

- The Vue, Vite, strict TypeScript, Pinia, Vue Router, and Tailwind shell is implemented with Arabic RTL, desktop sidebar, mobile menu, and locally bundled font and icons.
- POS, Tables, Inventory, Products, Purchases, Expenses, Reports, and Settings navigate to pages that explicitly mark the modules as pending.
- The legacy reference was added on `main` under the literal filename `MK%20COFFEE.html`. It remains byte-for-byte unchanged. Its color palette informs the new theme. Business-logic migration is outside this phase.
- The Tauri 2 Rust backend packages the frontend and has no persistence, external runtime service, or business IPC commands.
- Windows and Android build jobs are defined. See the [build guide](BUILD_GUIDE.md) for toolchain requirements and artifacts.
- SQLCipher, key management, password-protected backups, and business workflows are pending. See the [architecture](ARCHITECTURE.md) for the native SQLCipher evaluation and acceptance tests.

## Verification

Frontend dependency installation, strict type checking, linting, three Vitest tests, and the production build passed locally. Headless Chromium verified the production shell at 1280, 390, and 320 pixels, including RTL, responsive navigation, route reloads, and Cairo font loading under the production content security policy. No external requests were observed. Local Linux Rust check and test attempts stopped at missing GLib development metadata. The npm audit and workflow lint also passed.

- Windows x64 MSVC Rust formatting, check, and tests passed in GitHub Actions. The release job built and uploaded an unsigned NSIS installer with the offline WebView2 installer.
- Android ARM64 was built and packaged locally as an unsigned release APK. APK inspection confirmed the app ID, minimum SDK 26, and ARM64 native library. The package passed the 16 KB alignment check.
- GitHub Actions built and uploaded the unsigned Android release APK for ARM64 and x86-64. The hosted native builds used commit `156901b`. The follow-up adds documentation and frontend license notices.
- Native installation and runtime testing on a Windows workstation and an Android device or emulator remain pending. [Native build workflow](https://github.com/OmarReffat/MK-COFFEE/actions/runs/47441189199)

## Phase 01.1 — Foundation hardening

- The desktop rail collapses, route metadata controls content width, and mobile navigation supports keyboard focus and Escape. POS and inventory use the full-width shell.
- Typed Arabic and English resources centralize presentation and direction. Arabic remains the default. Diagnostics expose only a stable code and a fixed source.
- Workflows pin Rust and actions, audit npm dependencies, and check signed debug APKs and native launch separately from package creation.
- Offline Chromium smoke at 1440, 390, and 320 pixels with simulated safe-area insets at 390 pixels, five frontend tests, lint, TypeScript, Vite build, npm audit, Rust formatting, and workflow lint passed locally. The ARM64 Android release rebuilt locally and passed package metadata and 16 KB APK alignment checks.
- CI on Windows x64 passed release-mode Rust checks and tests and uploaded the NSIS installer. The packaged executable opened a native window, rendered Arabic Home, and navigated to Inventory through Windows UI Automation with external traffic directed to an unavailable proxy. Clean installation through NSIS remains unverified.
- CI built the Android release and debug APKs for ARM64 and x86-64. The debug APK passed signature verification and was installed on a hosted Android API 35 x86-64 emulator. With airplane mode enabled and Wi-Fi and mobile data disabled, startup, RTL layout, touch navigation, hardware Back, and local WebView requests passed.
- The emulator used Chromium WebView 124. It verified the basic flows listed above. System-bar and display-cutout inset behavior on the recommended WebView 144+ and physical handset testing remain pending. [Phase 01.1 checks](https://github.com/OmarReffat/MK-COFFEE/actions/runs/47453417650)
- The native and browser checks passed on commit `4af53d4`. The follow-up records results in documentation.
- Phase 02 proposes password-gated unlocking with distinct master password, database key, device key storage, and portable backup password. SQLCipher and business workflows remain pending.

## Repository baseline

The repository originally contained a README and a Git ignore file. Permanent engineering rules are maintained in [AGENTS.md](../AGENTS.md).

## Phase 02.1 — SQLite integration

The new database crate owns bundled SQLite, staged creation, versioned migrations, serialized transactions, and app-private file access. Standard SQLite replaces the earlier proposal for SQLCipher in this phase. Existing encrypted or unidentified files are preserved. Android builds require an explicit automatic backup exclusion policy.

Native platform builds and runtime checks are tracked separately from the database crate tests. The schema, authentication, permissions, backup/restore, and legacy import are separate checkpoints.

Local verification passed five database tests with SQLite 3.54.1. The native feature tree resolved one SQLite provider using bundled SQLite.

## Phase 02.2 — Schema and migrations

Version 2 adds normalized tables for local access control, configuration, audit, catalog, inventory, purchasing, sales, shifts, and expenses. The migration fixture upgrades a version 1 file, preserves its ledger record, and verifies integer monetary and quantity precision plus foreign-key enforcement. Business workflows remain pending.

## Phase 02.3 — Authentication checkpoint

Owner setup, Argon2id storage, login, logout, manual lock, password change, and native session expiry are implemented. The app shell is gated by native session status. Version 3 adds account security revisions. Authentication tests use synthetic runtime-generated credentials. Platform startup and IPC smoke tests run in CI. Inactivity configuration and user administration are tracked with authorization. Backup restore on first run and device-specific password timing remain pending.

## Phase 02.4 — User administration and permissions

Version 4 seeds owner, manager, cashier, and inventory clerk grants. Rust verifies session revisions and role grants inside protected administration transactions. Settings supports user creation and edits, role assignment, activation, disabling, employee password resets, and inactivity configuration. The schema and native service protect the last active owner. Sidebar and direct route access reflect authenticated permissions. Nine database tests and the frontend build and smoke checks passed locally.

Editable permission definitions, device-specific password benchmarks, and password-safe backup restore on first run remain pending. No real business data was used in tests.

## Phase 02.5 — Portable backups and restore

A versioned single-snapshot .mkb container uses SHA-256 and bounded input validation. The host tests verify consistent snapshot creation, damaged and malformed input rejection, successful restore, preserved accounts, and the local recovery copy. Settings has scoped native export, inspection, history, and explicit replacement confirmation. The first-run screen can restore a backup without creating a session. Android picker behavior, portable transfer in both directions, and interrupted-restore testing on both native platforms need verification. Automatic retention is deferred.

## Phase 02.6 — Explicit legacy import

Settings provides owner-authorized JSON selection, counts, duplicate detection, explicit staging confirmation, and a summary. Version 5 adds import metadata and staging tables. The format follows the original drinks, beans, invoices, expenses, openTables, and optional exportDate fields. Import takes a verified local recovery backup. Valuation, stock movement, tender, and date/time assumptions remain outside this checkpoint. Historical values are retained in staging and do not affect business workflows.

## Phase 02.7 — Platform verification

CI exercises the packaged authentication screen, owner setup, navigation, signatures, Android 16 KB APK and native ELF alignment, and synthetic two-way backup portability. See the [test report](PHASE_02_TEST_REPORT.md) for the local baseline and hosted acceptance criteria. Platform outcomes are reported separately from implementation.

The hosted run at revision 33efd08 passed Windows startup and owner setup, Android installation and offline authentication, 16 KB alignment, and both native cross-platform backup transfers. Each restored fixture reopened, authenticated, and retained its historical values. The final documentation records this verified revision. Native file-dialog workflows, clean NSIS installation, physical device operation, and power-loss behavior remain unverified. [Passing workflow](https://github.com/OmarReffat/MK-COFFEE/actions/runs/47536942782)

## Phase 02.1 follow-up — Targeted bug fixes

User administration displays localized inline errors for username format and duplicates, password policy, and missing roles. Client validation preserves the password and focuses the first invalid field. Rust still validates requests and enforces permissions. The SQLite provider and schema are unchanged.

Login and first-run owner setup share a centered, width-limited layout. On short screens the page scrolls to keep setup and backup restore controls reachable. Android applies system bar, display cutout, and keyboard insets at the activity content root. New packaged runtime results are tracked in PR #2.

Local verification passed ESLint, TypeScript, five frontend tests, the Vite build, and 16 Rust database tests. Offline Chromium smoke tests covered validation and password retention, centered desktop auth cards, and backup restore access in a shortened mobile viewport with simulated insets. Android system UI and keyboard behavior still require device verification.

## Phase 03.1 — Premium UI/UX

The presentation layer uses the approved references and the [design system](design/DESIGN_SYSTEM.md). The application has persistent cream and espresso themes, persistent Arabic or English direction, a collapsible desktop rail, a permission-aware mobile dock and More menu, and a compact profile menu. The dashboard renders permitted routes and development states. Login, owner setup, administration, backup and restore, and placeholders share theme surfaces and controls. The database, native permissions, legacy file, and Android inset implementation are untouched.

The offline production browser suite covers desktop and mobile at 1440, 390 and 320 pixels, both themes, locale persistence, keyboard navigation, synthetic Owner and Cashier permissions, authentication feedback, backup entry access, and simulated safe areas. The workflow uploads browser screenshots separately from native packages and runtime checks.

## Phase 03.2 — Tables Management

Tables now has a responsive grid, status counts, status filters, and permission-aware controls in Arabic and English. Owners and managers can add, edit, deactivate, reactivate, and safely delete tables. Cashiers can view tables and change service status. The inventory clerk has no default access. Rust checks permissions and validates input inside the native transaction. Out-of-service totals include inactive tables. Occupancy stays at zero until POS provides an active-order lifecycle.

Schema 6 extends the existing table records and preserves their IDs and order links. A newly created database starts with eight tables. Existing databases and restored backups keep their table records, including intentionally empty configurations. The restore path validates schema 5 backups against their original definition and migrates the staging copy before replacement. The existing plaintext database and backup format remain in use.

The Tables smoke suite exercises Cream and Espresso layouts at 320, 390, and 1440 px, Arabic and English, role-specific controls, form validation, state transitions, and Back handling. Native CI exercises persisted defaults, Android Back, and table records in cross-platform backup fixtures. Hosted runtime outcomes are tracked on the phase pull request.

## Inventory and accounting checkpoint — optional automatic deduction

The owner approved an exception to the previous manual-only inventory rule: products remain manual by default, with optional per-product automatic deduction. Schema 7 defines stable nested packaging (base unit, box, carton and further levels), conversion and counted-unit validation, opening stock, purchases and manual issues, separate estimated and additional unit costs, product recipes, transactional cash checkout, historical invoice cost and optional deductions, full cash reversals, operating expenses, and daily sales/profit/cash-flow reporting. Prices and stock quantities are entered by the operator; no business values are seeded. The original literal legacy HTML remains unchanged and staged legacy data is not automatically valued.

The Arabic/English views use existing theme and permission-aware navigation. Native grants restrict financial profit details separately from sales, and restrict refunds to owners/managers. Native backup migration preserves older supported snapshots. Full table order lifecycle (including held orders), product imagery/categories, taxes/discounts, shift reconciliation, non-cash payment methods, purchase/expense reversal and editing, stock movement history UI, and production encryption remain outstanding. This checkpoint does not replace those planned features.

Local verification passed 23 Rust database tests, nine frontend tests, TypeScript, ESLint, Rust formatting, and the Vite production build. Offline Chromium smoke checks passed at 1440, 390 and 320 px; additional mocked business UI checks at 1440 and 390 px covered nested inventory and the optional product toggle. Database tests use actual SQLite transactions and synthetic data. Windows/Android packaging and installed-device testing remain pending CI.

## 0.2.0 handover candidate — inventory add-ons, waste and search

Schema 8 is additive. Existing inventory stays ordinary by default and old invoices, purchases, user accounts and table records remain untouched. An authorized operator can enable an existing stock item as an add-on, set the base-unit quantity per serving and price (including zero), and enable optional automatic consumption. POS selects add-ons by count per invoice. Each add-on is a direct material reference, not a duplicate product. The original cash sale, all automatic material deductions and addon snapshot commit atomically. Reversals restore only the historical deducted quantities and historical cost. Manual add-on cost is estimated from the current stock valuation or last receipt when empty; unknown costs are explicitly flagged. A dated waste movement records reason, actor, package quantity and current inventory value; its loss appears separately in net profit, not cash flow. Manual issues retain their original semantics.

Arabic/English search normalizes diacritics and Arabic digit variants and filters products, add-ons, inventory, tables, dated purchases, waste, expenses and invoice numbers/items. The inventory list also filters ordinary or add-on materials. Date filters and report totals retain their previous scope. Version identifiers are 0.2.0. The handover job gathers checksummed installer/APK artifacts only after all existing verification jobs succeed. Optional production APK signing requires a protected, persistent owner-managed key and a main-branch manual dispatch. No signing secrets exist in source. See [handover](CLIENT_HANDOVER.md).

The preceding PR revision packaged Windows and both Android builds, passed Android runtime and backup portability, but failed Clippy and the legacy-placeholder Windows inventory smoke assertion. Both causes were corrected in this checkpoint. Local verification passed 27 native database tests (including schema 7 upgrade, add-on checkout/refunds, shared stock, waste, roles and backup), 12 frontend tests, Clippy with warnings denied, Rust formatting, strict TypeScript, ESLint, production Vite build and offline Chromium smoke at 1440, 390 and 320 px including add-on configuration, checkout, waste search and table search. Native packaging/runtime, signed-device installation and acceptance remain pending on the current revision. The release candidate is not a claim of production readiness; encryption and the other outstanding workflows remain deferred.
