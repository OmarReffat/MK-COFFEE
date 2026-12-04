# Architecture

## Application shell

The packaged frontend is the Vite production bundle embedded by Tauri. Vue Router uses hash navigation so a reload resolves within the embedded entry document. Route metadata drives the desktop sidebar, mobile menu, home links, and section pages. The root document sets Arabic and RTL. Layout uses logical direction, the locally bundled Cairo font, and Lucide icons compiled into the app. Theme tokens come from the legacy reference.

Pinia holds transient user-facing errors. Vue, router, and unhandled promise errors share a generic, dismissible Arabic message. The UI does not echo exception payloads. The production content security policy denies external connections. Phase 01 grants no plugin capabilities and exposes no custom IPC commands.

## Database boundary for the next phase

The Rust backend will own the SQLCipher connection, app-private database path, migrations, and transactions. Expose use-case commands with validated request and response types. Keep SQL and database keys behind the Rust boundary. Structure the database module around connection initialization, versioned migrations, and transaction-scoped repositories. Run blocking database work off the UI thread and serialize writers for transaction consistency. Commit each migration and its schema version together.

Use a generated database key stored via an OS-backed adapter. Investigate DPAPI with user scope on Windows and wrapping the database key with Android Keystore through a narrow native adapter. Treat unavailable or invalid keys as an explicit locked state and preserve the existing file. Keep portable backup encryption separate from device key storage. Specify a versioned password-based KDF and authenticated encryption format before implementing backup and restore. Stage and validate restores before replacing a database.

### SQLCipher candidate

Evaluate `rusqlite` with the `bundled-sqlcipher-vendored-openssl` feature for native Rust linking. It builds SQLCipher and its crypto dependency rather than depending on stock SQLite or the operating system's database library. Inspect the resolved Cargo feature tree to ensure that a single SQLite provider is linked. Use the Windows MSVC toolchain and the Android NDK toolchain for each shipped ABI. Vendored OpenSSL can require additional C build tooling, Perl, and a make utility. Confirm the exact dependencies and linker outputs in the platform spike, including Android native library page-size alignment.

Before running schema queries, apply the key without logging SQL or key values, check that `PRAGMA cipher_version` reports SQLCipher, and verify access with a keyed schema read. The acceptance tests must create a database, commit synthetic rows, close it, reopen it with the correct key, and reject wrong keys, missing keys, and ordinary SQLite readers. Confirm no plaintext rows in database, journal, or backup artifacts. Exercise failure and recovery for migrations and password-protected restores on both Windows and Android. Require an Android device or emulator run in addition to compiling and linking the APK. There is no database dependency or persistence implementation in Phase 01. SQLCipher compatibility remains unverified.

- [rusqlite native build features](https://github.com/rusqlite/rusqlite#notes-on-building-rusqlite-and-libsqlite3-sys)
- [SQLCipher API and verification pragmas](https://www.zetetic.net/sqlcipher/sqlcipher-api/)
- [Android support for 16 KB page sizes](https://developer.android.com/guide/practices/page-sizes)
