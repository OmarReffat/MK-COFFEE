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

## Phase 03.3 — POS, Drinks Catalog, Orders and Invoices

The local catalog, POS, open orders, invoice history, and receipt views are wired to native transactions. Checkout snapshots completed sales and records a local cash, card or electronic payment. Open orders drive table occupancy. Schema 7 preserves previous records and stages older backups before replacement. Product images live in the database snapshot. See [architecture](ARCHITECTURE.md) for amount rules, invoice numbering, permissions and printing limitations.

Thermal layouts are presented at 58 mm and 80 mm with high-contrast output. Native print destinations depend on WebView2 or Android PrintManager. CI covers the packaged order and checkout IPC workflows and database portability. Physical thermal output and driver-specific paper handling require device verification. Coffee beans and weight-based sales remain outside this phase.

## Phase 03.4 checkpoints 01–02 — Navigation and session lock

Change Password is an authenticated route within the shared shell. Its dashboard link and the existing service navigation remain available. Account Settings opens the authorized settings route from the profile menu. Locking removes the active native session and keeps only the suspended account ID. The locked screen resolves the current account and roles. Unlock checks the current password and grants. Leaving the lock screen to switch accounts clears the suspended identity. The webview unmounts protected screens and retains only the intended route for an authorized unlock. Persisted orders remain available.

### Checkpoints 03–06 — Shared stock and weighed sales

Schema 8 extends products and the existing inventory ledger. Existing products migrate to Regular. Stock-tracked and weighed products share an inventory record. The reserved quantity is derived from persisted open order lines. Checkout records physical movements in the same transaction as payment. The Beans view uses the catalog and stock history. The cashier may select a preset weight or enter grams or kilograms. Rust prices the total line from its snapshot per-kilogram price and rounds half up to a piastre.

### Checkpoint 07 — Paid invoice administration

Schema 9 records paid, cancelled and deleted invoice states and creates an append-only administration record for each cancellation or deletion. The Owner must verify their password and submit a reason. A return links to actual original stock deductions, with one restoration reference per deduction. The existing invoice number, item snapshots and payment survive. Normal history hides deleted invoices and net sales include only paid invoices. Owners can inspect deleted receipts, which cannot be printed through the receipt action.

### Checkpoint 08 — Isolated demo mode

The Settings action requires the Owner password and creates an isolated temporary SQLite database. It seeds 50 products, five open orders, 50 issued invoices, and stock and administration events through the same native sales commands. Demo actions never act on the production connection. Backup, restore and legacy import operate only in the production profile. Repeated entry into an active demo does not reseed data. Removal drops the demo database and returns to production sign-in.

### Checkpoints 09–14 — Compatibility and verification

Migrations 8 and 9 are additive. A synthetic Phase 03.3 schema 7 backup was restored locally and upgraded to schema 9. It retained the regular product, open order, and invoice without introducing stock for the legacy sale. The hosted portability fixture covers a mixed order, reservations, issued and deleted receipts, and the financial and stock movements after restoration. SQLite and portable backups remain plaintext.

ESLint, strict TypeScript, the Vite production build, nine Vitest tests, Rust formatting, Clippy, and 25 database tests passed. Offline Chromium smoke covered 320, 390 and 1440 px in Arabic and English and both themes. The screenshot artifact includes product and bean catalogs, weight input, stock movements, invoice administration, demo controls and both receipt formats.

The [hosted workflow](https://github.com/OmarReffat/MK-COFFEE/actions/workflows/foundation.yml) builds the NSIS installer and both Android profiles, then runs Windows UI Automation, Android offline emulator checks, and cross-platform backup restoration. The signed debug APK is intended for testing. Physical device, clean NSIS installation, and physical thermal printer verification are pending.

## Phase 04 — Connected inventory and shop finances

Schema 10 extends the shared inventory ledger with internal items, editable categories, package conversions, optional POS consumables, ingredient snapshots, exact reservations, and cost snapshots. Purchases, expenses, cash entries, and reporting use native authorization and transactions. Existing products keep their recipes empty until configured. Checkout applies dine-in and takeaway conditions and snapshots costs and the category. Owner invoice administration can return all eligible recorded deductions, only direct stock, or no stock.

The dashboard draws financial totals, cash movements, live order and stock information, recent activity, and product performance from SQLite. Profit excludes purchase spending, flags incomplete costs, and includes known inventory losses. Actual cash refunds require a separate Owner confirmation. Reports and ledgers use a native CSV save picker.

Schema 11 snapshots expected cash when an Owner records a closing count. Local tests cover carry-forward and independently confirmed cash refunds. Local tests also cover the specified mixed tea and retail sale, takeaway-only shortage, shared beans, rollback, preserved open-order ingredients, duplicate submissions and reversals, package conversion, and the 1,000 EGP sales scenario with 700 EGP gross profit, 600 EGP estimated net profit, and 500 EGP cash flow. Windows, Android and two-way restore checks are tracked in the Phase 04 workflow. Physical printers, a clean NSIS installation, and physical device verification remain pending. SQLite and portable backups remain plaintext.

The first Phase 04 hosted run created the Windows schema 11 fixture, but GitHub's artifact storage quota prevented its upload. The workflow now transfers signed smoke-test inputs and synthetic backup fixtures between jobs via exact per-run cache keys. Public build and screenshot uploads still fail the workflow when GitHub rejects them.

Phase 04 release recovery uses the original verified run cache. Temporary Actions downloads expire after one day.

### Private menu starter handover

Generated two schema 11 production-profile starter backups from the supplied café menu. The clean backup contains the catalog, offline product images and estimated stock configuration. The sample backup adds synthetic trading activity. Restored both through the released Phase 04 database backend and tested weighed, prepared takeaway and direct-stock sales on separate copies. The native Windows and Android file-picker flows were outside this verification. Backups and account handover files remain outside the public repository and release.

## Phase 04.1 shop management and monthly accounts

The product editor can create dedicated stock or use an existing inventory item's balance. Schema 12 preserves existing direct links and adds shared links and catalog archival. The Owner can inspect dependencies, archive records with history, restore them, and reconcile duplicate stock using an explicitly counted balance. Schema 13 adds authorized staff consumption at snapshotted cost and separately recorded settlements. Monthly consumption is excluded from retail sales, and only cash settlements increase the till.

Native package and restore results are tracked by the Phase 04.1 delivery workflow. Monthly statements support CSV export and use the native receipt printing path after checking statement access. Physical printer and Android print service behavior must be verified separately.

## Inventory waste, invoice extras, and app search

Owners can record waste from the inventory movement view with a quantity and mandatory reason. The native ledger records the actor, amount, and estimated loss when cost is known. Waste cannot reduce inventory below existing reservations.

Schema 14 adds an editable unit selling price for enabled POS extras. A single invoice can include up to ten extra units across all selected items. The checkout saves a separate receipt line per extra and uses the same stock ledger as regular items. Existing extra prices start at zero. Previously saved open orders with weight or volume extras or more than ten units require adjustment before checkout.

The authenticated header searches authorized catalog, inventory, table, open order, ordinary invoice, purchase, and expense records and links to their pages. Search runs locally and excludes deleted invoices and monthly account invoices.

Local verification covers the ten-unit limit, invoice prices and totals, reservation and reversal idempotency, Owner-only waste with protected reservations, and opening a matching invoice from an Arabic-digit search. Windows and Android packaging and runtime checks run through the existing Foundation workflow.

## 0.2.1 — Windows database compatibility recovery

The 0.2.0 candidate built from the earlier main branch was not an upgrade of the Phase 04.1 application: its independent migrations 7–8 conflicted with the established 7–14 history. Version 0.2.1 is based on the Phase 04.1 lineage and preserves migrations 1–14 and all existing records, application identity, database path, and business features. A read-only compatibility check rejects newer schemas and the divergent candidate before opening for writes; the authentication screen reports a localized actionable error. Existing backups are still checked against the expected schema. No automatic downgrade, deletion, reset, or divergent-schema import is performed.

This is a recovery-only release; the separate requested nested-package and opt-in auto-deduction changes need to be reconciled with the established inventory ledger before delivery. Do not use the 0.2.0 candidate or its demo backup with the Phase 04.1 database. Copy the full Windows application data folder (`%LOCALAPPDATA%\com.mkcoffee.pos`) while the app is closed before upgrading.

Synthetic SQLite checks verified migration and retained products/invoice totals from established schema 6, 7, 8, 11, 13 and 14. New native regression tests cover both production-lineage reopening and rejection of the divergent candidate without modifying its file. ESLint, TypeScript and nine existing frontend unit tests passed locally. Native tests and installer verification are delegated to hosted Foundation checks because the local offline Rust cache lacks the image dependency. No testing has been performed on the customer's actual database or Windows computer.


## 0.2.2 — Password and POS discount usability

- Initial owner setup, password changes, new user creation and employee password resets accept any nonempty password up to the existing 256-byte transport limit. Password confirmation, Argon2id hashing with random salts, login throttling, account authorization and session revocation are preserved. Strong passwords remain recommended.
- Any authenticated account with the existing POS sales permission can apply, change or remove a retail discount. The order screen and payment dialog both expose the existing validated discount action; monthly employee consumption remains cost-based. The native discount operation records the actor and retains existing discount bounds, atomic checkout and revision checks; users without POS sales access remain forbidden.
- Schema 14, migration SQL, application identifier and data paths remain unchanged, so the update does not require database replacement or a privilege migration. The existing pos.discount permission remains in schema metadata for backward backup validation but does not gate the sales action.
- Local ESLint, TypeScript, 9 Vitest tests and Vite build passed. Native regression tests cover short setup/change/create/reset, cashier discount, and an unauthorized clerk; browser smoke covers the cashier discount action in the payment dialog and short-password creation. Local native tests are blocked by a missing image crate in the offline cache, and local browser smoke is blocked by the missing Chromium executable. Packaged Windows and Android verification is tracked by the Foundation workflow; physical-device and customer-database checks remain pending.

## 0.2.3 — Accessible stock waste on mobile and desktop

- Every user with `inventory.adjust` can record waste through the existing inventory adjustment action. This includes the default Owner, Manager and Inventory Clerk, but not the default Cashier. The permission is enforced in Rust before executing the transaction. Mandatory reasons, actor auditing, loss valuation, available-stock limits, reservations and operation idempotency are unchanged.
- A direct Record waste button appears on each inventory card with available stock, including on narrow Android screens. It opens the existing adjustment dialog for that exact item, displays its available balance and preselects the waste movement. The Arabic movement label now matches the button (`هالك`). The movement-history entry point remains accessible.
- Schema 14, existing migrations and permission grants, identifiers and database paths are unchanged. No database replacement is required.
- Local ESLint, TypeScript, nine Vitest tests, Vite production build and Rust formatting passed. Expanded Rust regression coverage checks Owner, Manager, Inventory Clerk and denied Cashier, reservation and quantity bounds, idempotency and actor attribution. The offline Rust cache lacks the image crate and the installed Chromium launcher has no binary; native and responsive browser checks therefore run on hosted CI. The browser smoke checks the direct waste action and balance update across narrow and wide viewports, as well as hidden controls for read-only users. The packaged Android smoke also submits the direct waste dialog and verifies the persisted physical balance. Physical device installation remains unverified.
