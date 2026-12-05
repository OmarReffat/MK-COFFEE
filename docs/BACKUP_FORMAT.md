# MK COFFEE backup format

A version 1 file uses the 8 ASCII bytes MKCOFFEE, a four-byte little-endian JSON manifest length, a UTF-8 JSON manifest, then exactly one complete SQLite snapshot. The manifest is limited to 4096 bytes. The snapshot is limited to 128 MiB. Version 1 accepts the current application schema version. The manifest records the container version, application version, schema version, UTC creation time, byte count, and lowercase SHA-256 checksum. Extra fields and trailing bytes are rejected. The format has no paths, archive entries, symlinks, or compression.

SQLite's online backup API creates a consistent snapshot with the source connection serialized during copying. The app checks size, checksum, application ID, schema version and definitions, SQLite integrity, foreign keys, and the presence of an active owner with a supported password hash before restore. SHA-256 detects accidental corruption. It does not authenticate the file. Restore only files obtained from trusted sources. The file contains plaintext business data and hashed authentication records.

Windows saves through a native file dialog and publishes a staged file without overwriting a chosen existing file. Android uses a document-provider URI and a scoped file descriptor from the system picker. No general filesystem capability is granted to Vue. Document providers may impose their own durability and location behavior. The app requires write and sync to succeed before recording backup success. Export history is recorded after export and therefore may lag the external artifact if the history transaction fails.

Cross-platform portability is a design goal. See the test report for verified platforms.
