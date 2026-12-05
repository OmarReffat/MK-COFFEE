# Architecture

## Application shell

The packaged frontend is the Vite production bundle embedded by Tauri. Vue Router uses hash navigation so a reload resolves within the embedded entry document. Route metadata drives the desktop sidebar, mobile menu, home links, and section pages. The root document sets Arabic and RTL. Layout uses logical direction, the locally bundled Cairo font, and Lucide icons compiled into the app. Theme tokens come from the legacy reference.

Arabic and English message tables share one typed lookup. Arabic and RTL are the boot defaults. Locale changes can set language and direction centrally, including the page title. A persisted language preference or language picker can be added with Settings. POS and inventory opt into full-width content through route metadata.

Pinia holds a transient diagnostic containing only a stable error code and a fixed source. Vue, navigation, global errors, and unhandled rejections map to localized messages. Raw exception values, stacks, URLs, input values, and other dynamic details stay out of state and logs.

## Production WebView boundary

The CSP confines scripts, fonts, and styles to the packaged origin, allows local and data images, and limits connection requests to Tauri-local IPC. The app exposes scoped authentication, administration, backup, and legacy import commands and grants no remote capabilities, shell or filesystem permissions, nor a scoped asset protocol. The debug APK enables WebView inspection for testing. Keep it out of production distribution.

For Phase 02, register named Rust commands for the local main WebView and explicitly scope any Tauri permissions to the commands and window that need them. Keep public commands few and validate arguments and unlock state on the Rust side. Verify actual IPC transport on both platforms. If fetch-based IPC requires a CSP change, permit only Tauri's local IPC origins, such as `ipc:` and `http://ipc.localhost` as appropriate to the configured transport and scheme. Keep external origins and wildcard access disabled. Keep the database path and OS key APIs in Rust and avoid frontend filesystem, process, or shell grants.

## Database boundary

Rust owns app-private persistence using bundled SQLite. The connection module controls database opening, migration, and write transactions. Future repositories use that boundary independently of the storage format and platform. Tauri schedules initialization on a blocking worker. The capability grants typed application commands to the local main WebView. The native document picker returns only the explicitly selected handle.

Phase 02 deliberately uses plaintext SQLite. Filesystem access can bypass application authorization. Password hashing remains required for the authentication milestone. Existing encrypted, unidentified, and corrupt files are never silently reset. See the [database design](DATABASE.md) and [future encryption migration](FUTURE_ENCRYPTION.md).
