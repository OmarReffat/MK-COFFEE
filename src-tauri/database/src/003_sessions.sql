ALTER TABLE users ADD COLUMN security_revision INTEGER NOT NULL DEFAULT 0 CHECK (security_revision >= 0);
