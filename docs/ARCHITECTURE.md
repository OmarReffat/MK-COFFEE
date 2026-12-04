# Architecture

## Application shell

The packaged frontend is the Vite production bundle embedded by Tauri. Vue Router uses hash navigation so a reload resolves within the embedded entry document. Route metadata drives the desktop sidebar, mobile menu, home links, and section pages. The root document sets Arabic and RTL. Layout uses logical direction, the locally bundled Cairo font, and Lucide icons compiled into the app. Theme tokens come from the legacy reference.

Arabic and English message tables share one typed lookup. Arabic and RTL are the boot defaults. Locale changes can set language and direction centrally, including the page title. A persisted language preference or language picker can be added with Settings. POS and inventory opt into full-width content through route metadata.

Pinia holds a transient diagnostic containing only a stable error code and a fixed source. Vue, navigation, global errors, and unhandled rejections map to localized messages. Raw exception values, stacks, URLs, input values, and other dynamic details stay out of state and logs.

## Production WebView boundary

The CSP confines scripts, fonts, and styles to the packaged origin, allows local and data images, and sets `connect-src 'none'`. The app exposes no custom commands, remote capabilities, shell or filesystem permissions, nor a scoped asset protocol. The debug APK enables WebView inspection for testing. Keep it out of production distribution.

For Phase 02, register named Rust commands for the local main WebView and explicitly scope any Tauri permissions to the commands and window that need them. Keep public commands few and validate arguments and unlock state on the Rust side. Verify actual IPC transport on both platforms. If fetch-based IPC requires a CSP change, permit only Tauri's local IPC origins, such as `ipc:` and `http://ipc.localhost` as appropriate to the configured transport and scheme. Keep external origins and wildcard access disabled. Keep the database path and OS key APIs in Rust and avoid frontend filesystem, process, or shell grants.

## Database boundary for the next phase

The Rust backend will own the SQLCipher connection, app-private database path, migrations, and transactions. Expose use-case commands with validated request and response types. Keep SQL and database keys behind the Rust boundary. Structure the database module around connection initialization, versioned migrations, and transaction-scoped repositories. Run blocking database work off the UI thread and serialize writers for transaction consistency. Commit each migration and its schema version together.

### Proposed password-gated unlock

Start the app with the database locked. Require a master password before opening the database or invoking any command that reads or mutates protected data. Design and verify an authenticated key envelope that requires password-derived material for unlock. Device key protection alone must not satisfy that gate.

- **Master password** is the local operator's unlock credential. Derive key material with a reviewed password KDF, a random salt, and versioned cost parameters. Keep it out of persistent storage, logs, and long-lived frontend state.
- **Database encryption key** is a randomly generated, independent key for SQLCipher. Keep it behind the Rust boundary. Unwrap it only after successful authorization and discard in-memory key material as soon as practical after locking.
- **Device key storage** protects device-bound key material using Windows user-scope DPAPI or Android Keystore through a narrow native adapter. Define how it combines with the password gate. A missing device key or a failed password must keep the database locked and preserve its file.
- **Portable backup password** is a separate password for export and restore. Use its own salt, KDF parameters, and authenticated envelope. A restore must work independently of the original device's key storage. Stage and validate restored data before replacing an existing database.

These are Phase 02 design requirements. SQLCipher, key envelopes, authentication and restore behavior are unimplemented.

### SQLCipher candidate

Evaluate `rusqlite` with the `bundled-sqlcipher-vendored-openssl` feature for native Rust linking. It builds SQLCipher and its crypto dependency rather than depending on stock SQLite or the operating system's database library. Inspect the resolved Cargo feature tree to ensure that a single SQLite provider is linked. Use the Windows MSVC toolchain and the Android NDK toolchain for each shipped ABI. Vendored OpenSSL can require additional C build tooling, Perl, and a make utility. Confirm the exact dependencies and linker outputs in the platform spike, including Android native library page-size alignment.

Before running schema queries, apply the key without logging SQL or key values, check that `PRAGMA cipher_version` reports SQLCipher, and verify access with a keyed schema read. The acceptance tests must create a database, commit synthetic rows, close it, reopen it with the correct key, and reject wrong keys, missing keys, and ordinary SQLite readers. Confirm no plaintext rows in database, journal, or backup artifacts. Exercise failure and recovery for migrations and password-protected restores on both Windows and Android. Require an Android device or emulator run in addition to compiling and linking the APK. There is no database dependency or persistence implementation in Phase 01. SQLCipher compatibility remains unverified.

- [rusqlite native build features](https://github.com/rusqlite/rusqlite#notes-on-building-rusqlite-and-libsqlite3-sys)
- [SQLCipher API and verification pragmas](https://www.zetetic.net/sqlcipher/sqlcipher-api/)
- [Android support for 16 KB page sizes](https://developer.android.com/guide/practices/page-sizes)
