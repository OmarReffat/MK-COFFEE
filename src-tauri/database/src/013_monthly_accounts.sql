CREATE TABLE monthly_accounts (
 user_id TEXT PRIMARY KEY REFERENCES users(id),
 enabled INTEGER NOT NULL CHECK(enabled IN (0,1))
) STRICT;
ALTER TABLE invoices ADD COLUMN monthly_user_id TEXT REFERENCES monthly_accounts(user_id);
CREATE INDEX invoice_monthly_user_date ON invoices(monthly_user_id,business_date);
CREATE TABLE monthly_settlements (
 id TEXT PRIMARY KEY,
 user_id TEXT NOT NULL REFERENCES monthly_accounts(user_id),
 amount_minor INTEGER NOT NULL CHECK(amount_minor>0),
 method TEXT NOT NULL CHECK(method IN ('cash','card','electronic')),
 actor_id TEXT NOT NULL REFERENCES users(id),
 business_date TEXT NOT NULL DEFAULT (date('now','localtime')),
 recorded_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
) STRICT;
CREATE INDEX settlement_monthly_date ON monthly_settlements(user_id,business_date);
INSERT INTO permissions(code) VALUES ('monthly.checkout');
INSERT INTO role_permissions(role_id,permission) SELECT id,'monthly.checkout' FROM roles WHERE code='owner';
CREATE TABLE monthly_cashier_grants (user_id TEXT PRIMARY KEY REFERENCES users(id)) STRICT;
