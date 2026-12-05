INSERT INTO permissions (code) VALUES ('legacy.import');
INSERT INTO role_permissions (role_id, permission)
SELECT id, 'legacy.import' FROM roles WHERE code = 'owner';

CREATE TABLE legacy_imports (
    id TEXT PRIMARY KEY CHECK(length(id) = 36),
    source_export_date TEXT,
    actor_id TEXT NOT NULL REFERENCES users(id),
    imported_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;

CREATE TABLE legacy_records (
    id TEXT PRIMARY KEY CHECK(length(id) = 36),
    import_id TEXT NOT NULL REFERENCES legacy_imports(id),
    domain TEXT NOT NULL CHECK(domain IN ('drink', 'bean', 'invoice', 'expense', 'open_table')),
    source_key TEXT NOT NULL,
    payload TEXT NOT NULL CHECK(json_valid(payload)),
    business_date TEXT,
    amount_minor INTEGER,
    cost_minor INTEGER,
    UNIQUE (domain, source_key)
) STRICT;
CREATE INDEX legacy_records_by_import ON legacy_records(import_id);
