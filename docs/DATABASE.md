# Database foundation

The native database crate uses `rusqlite` with its `bundled` feature. The app resolves the platform-local data root through Tauri and opens `mkcoffee.db` beneath it. Windows uses the current user's local app data for `com.mkcoffee.pos`. Android uses the application-private data directory returned by the native activity. The generated Android manifest disables automatic backup and supplies cloud and device transfer exclusions.

Startup uses a blocking task and manages a single connection behind a mutex. Write transactions begin IMMEDIATE, commit on success, and roll back on error. Foreign keys are enabled, the busy timeout is five seconds, and synchronous durability is FULL. New databases use SQLite's default DELETE rollback journal. WAL is deferred until its backup and restore lifecycle is designed. Closing the last native database owner drops its connection and releases its resources.

First creation stages a migrated file in the target directory, flushes it, then publishes it without replacing an existing file. Unix directories and temporary database files use restrictive permissions. Windows relies on the user-local directory ACL. Existing files must have a SQLite header and the MK COFFEE application ID. The module rejects unfamiliar files, failed integrity checks, unavailable storage, and newer schema versions. It does not repair or overwrite them.

The database is unencrypted. Anyone with sufficient filesystem access can read or modify it outside the app. IPC never exposes SQL or the internal path. The schema and authentication checkpoints build on this boundary.
