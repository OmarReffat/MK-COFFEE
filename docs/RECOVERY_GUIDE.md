# Recovery guide

Use Settings to export and inspect a backup before relying on it. Store a verified copy on a separate device or medium. Automatic snapshots and retention are deferred. The private recovery file on the same device cannot protect against device loss.

When replacing a database, the app acquires the application database lock, stages and validates the candidate, and saves a SQLite snapshot as mkcoffee.before-restore.db beside the active file. It closes the live connection before atomically publishing the staged database. It reopens the result and attempts to recover the previous snapshot if publication or reopen fails. Both files reside on the same filesystem. The native session is discarded before replacement. Sign in with credentials from the restored database. The recovery file contains the previous database in plaintext.

If the app reports a recovery failure or finds a missing database with a recovery file present, close the app and preserve copies of the entire application data directory. Do not create a blank replacement or remove the recovery file. Have the recovery snapshot validated before replacing any file. A lost sole-owner password has no in-app bypass.

Before changing Android signing identities or reinstalling MK COFFEE, create and verify a portable backup. Uninstalling can delete the app-private database and its local recovery file.
