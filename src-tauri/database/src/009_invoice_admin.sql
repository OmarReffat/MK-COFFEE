ALTER TABLE invoices ADD COLUMN status TEXT NOT NULL DEFAULT 'paid' CHECK(status IN ('paid','cancelled','deleted'));
CREATE TABLE invoice_admin_events (
    id TEXT PRIMARY KEY CHECK(length(id)=36),
    invoice_id TEXT NOT NULL REFERENCES invoices(id),
    action TEXT NOT NULL CHECK(action IN ('cancel','delete')),
    actor_id TEXT NOT NULL REFERENCES users(id),
    actor_name TEXT NOT NULL,
    reason TEXT NOT NULL,
    restored_stock INTEGER NOT NULL CHECK(restored_stock IN (0,1)),
    financial_reversal_minor INTEGER NOT NULL CHECK(financial_reversal_minor>=0),
    recorded_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    UNIQUE(invoice_id,action)
) STRICT;
INSERT INTO permissions(code) VALUES ('invoices.admin');
INSERT INTO role_permissions(role_id,permission) SELECT id,'invoices.admin' FROM roles WHERE code='owner';
INSERT INTO permissions(code) VALUES ('demo.manage');
INSERT INTO role_permissions(role_id,permission) SELECT id,'demo.manage' FROM roles WHERE code='owner';
