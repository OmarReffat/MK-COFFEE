# Future encryption migration

A future SQLCipher release should open the existing SQLite database and write a separate encrypted destination with independently managed key material. Transfer through a verified format and check schema versions, record counts, foreign keys, and integrity before publication. Keep the original database intact until the new database is closed, reopened with the right key, and verified. Preserve a recoverable rollback path for interrupted migration.

Review plaintext backups, old database remnants, and journal files before making any claims about at-rest protection. Establish key recovery and cross-platform compatibility first. This migration and key management are deferred.
