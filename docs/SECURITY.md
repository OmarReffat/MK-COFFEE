# Security boundaries

Phase 02 uses unencrypted SQLite. Someone with sufficient access to the host filesystem may read or change business data, account data, and the audit trail outside the application. Password hashes are salted and one-way. The audit trail is an application record, not a tamper-proof ledger.

The application IPC capability is local and applies to the Tauri main window. Its commands accept a closed set of typed operations. The CSP permits only Tauri's IPC scheme and local origin for connection requests. There are no network, shell, or filesystem grants to the WebView. Failures crossing the boundary use bounded diagnostic codes and never return database error detail, paths, or hashes.

Android automatic backup is disabled and the app-private directories are excluded from cloud backup and device transfer. Portable export requires explicit user selection and native authorization. Preserve suspected encrypted or unidentified databases for explicit recovery instead of resetting them.
