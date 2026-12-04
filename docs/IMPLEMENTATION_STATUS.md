# MK COFFEE implementation status

## Phase 01 — Project foundation

- The Vue, Vite, strict TypeScript, Pinia, Vue Router, and Tailwind shell is implemented with Arabic RTL, desktop sidebar, mobile menu, and locally bundled font and icons.
- POS, Tables, Inventory, Products, Purchases, Expenses, Reports, and Settings navigate to pages that explicitly mark the modules as pending.
- The legacy reference was added on `main` under the literal filename `MK%20COFFEE.html`. It remains byte-for-byte unchanged. Its color palette informs the new theme. Business-logic migration is outside this phase.
- The Tauri 2 Rust backend packages the frontend and has no persistence, external runtime service, or business IPC commands.
- Windows and Android build jobs are defined. See the [build guide](BUILD_GUIDE.md) for toolchain requirements and artifacts.
- SQLCipher, key management, password-protected backups, and business workflows are pending. See the [architecture](ARCHITECTURE.md) for the native SQLCipher evaluation and acceptance tests.

## Verification

Frontend dependency installation, strict type checking, linting, three Vitest tests, and the production build passed locally. Headless Chromium verified the production shell at 1280, 390, and 320 pixels, including RTL, responsive navigation, route reloads, and Cairo font loading under the production content security policy. No external requests were observed. Local Linux Rust check and test attempts stopped at missing GLib development metadata. Consult PR #1 for native build results.

## Repository baseline

The repository originally contained a README and a Git ignore file. Permanent engineering rules are maintained in [AGENTS.md](../AGENTS.md).
