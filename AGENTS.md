# MK COFFEE engineering rules

## Task workflow

- Before starting each task, read this file and `docs/IMPLEMENTATION_STATUS.md`. Inspect the repository, its existing implementation, and its working tree before making changes.
- Deliver complete, functional features within the requested phase. Preserve existing behavior unless the task calls for a change.
- Update `docs/IMPLEMENTATION_STATUS.md` after each task with the implementation state, verification results, and outstanding limitations. Record permanent engineering rules and architectural decisions in this file.
- Create meaningful Git commits and prepare a pull request when the environment supports it. Never merge a pull request automatically.

## Architecture and compatibility

- Preserve the original legacy business reference byte-for-byte. It is tracked under the literal filename `MK%20COFFEE.html`. Keep application changes in implementation files.
- Keep the application free of external runtime network dependencies. Build-time dependency retrieval and GitHub Actions are separate from application runtime.
- Run without an external backend, cloud services, or SQL Server.
- Maintain Windows and Android compatibility. When the execution environment cannot build a supported Windows or Android binary, configure GitHub Actions to build it using the project's actual toolchain.

## Security

- Preserve encryption at rest wherever encrypted storage is used. Never silently replace encrypted storage with plaintext, including through a fallback or migration.
- Keep passwords, encryption keys, credentials, and business data out of commits, logs, tests, build artifacts, and public reports. Use synthetic data for verification.

## Coding and verification

- Follow existing code and tooling conventions. Reuse existing logic where it preserves correctness, and avoid unrelated changes.
- Run relevant tests, linting, type checking, and builds. Fix discovered regressions before completing the task.
- Report failed checks, environment limitations, incomplete functionality, and unverified platform builds. Claim verification only for checks actually performed successfully.

## Application foundation

- Use Vue 3 Composition API with `<script setup>`, strict TypeScript, Pinia, Vue Router, Tailwind CSS, and a Rust backend on Tauri 2. Keep route metadata, error reporting, and theme tokens centralized.
- Default to Arabic and RTL. Use logical layout properties and bundle UI assets and their license notices locally.
- Keep authoritative business data out of browser storage. The Rust backend owns persistence and provides typed business operations. Do not expose raw SQL or keys to the frontend.
- Phase 02 uses bundled, unencrypted SQLite. Document direct filesystem access risks and preserve any encrypted or unrecognized existing database. Password hashing remains required.
- Commit npm and Cargo lockfiles. Keep generated Android projects and native artifacts out of source control while the standard Tauri template suffices.

- Keep localized messages and direction centralized. Verify keyboard focus, mobile navigation, and offline asset loading against the packaged CSP.
- Restrict diagnostics to stable codes and allowlisted metadata. Keep untrusted exception details and secret values out of UI state and logs.
- Pin Rust and workflow actions to reviewed versions. Verify debug APK signatures in CI, keep debug signing keys disposable, and record native runtime and packaging results separately.
- Follow the [MK COFFEE design system](docs/design/DESIGN_SYSTEM.md) for UI work. Inspect the approved reference images before implementing new screens, and keep their illustrative business values out of runtime.
- Use a single inventory ledger for direct products and supplies. Snapshot configured ingredient requirements on open order lines and apply them transactionally at checkout.
- Keep table configuration and service changes in Rust transactions. Cashiers may view tables and change service status. Table configuration and deletion require the owner or manager grant, and deletion must preserve order history.
- Seed default café tables only when creating a new database. Keep existing configurations and restored records intact. Derive occupancy from active POS orders once the order lifecycle is implemented.
- Use Rust and integer minor units for authoritative sale calculations. Check order revisions, snapshot item prices and names, and complete payment, invoice creation, and table release atomically.
- Keep checkout idempotent by order and keep completed invoices available for reprinting. Printing and export must never write another sale.
- Keep each stock balance tied to one inventory ID when adding product links. Preserve archived references and audit balance changes.
- Keep staff consumption at snapshotted cost separate from retail sales. Record settlements independently and count only cash settlements in the till.
