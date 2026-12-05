ALTER TABLE cafe_tables ADD COLUMN number INTEGER NOT NULL DEFAULT 1 CHECK(number BETWEEN 1 AND 2147483647);
ALTER TABLE cafe_tables ADD COLUMN active INTEGER NOT NULL DEFAULT 1 CHECK(active IN (0, 1));
ALTER TABLE cafe_tables ADD COLUMN out_of_service INTEGER NOT NULL DEFAULT 0 CHECK(out_of_service IN (0, 1));
ALTER TABLE cafe_tables ADD COLUMN created_at TEXT NOT NULL DEFAULT '';
ALTER TABLE cafe_tables ADD COLUMN updated_at TEXT NOT NULL DEFAULT '';

-- Preserve IDs and labels so existing order references remain valid.
WITH numbered AS MATERIALIZED (
    SELECT id, row_number() OVER (ORDER BY label, id) AS number FROM cafe_tables
)
UPDATE cafe_tables
SET number = (SELECT numbered.number FROM numbered WHERE numbered.id = cafe_tables.id),
    created_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'),
    updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now');

CREATE UNIQUE INDEX cafe_tables_number ON cafe_tables(number);
CREATE INDEX orders_table_id ON orders(table_id);

INSERT INTO permissions (code) VALUES ('tables.configure');
INSERT INTO role_permissions (role_id, permission)
SELECT id, 'tables.configure' FROM roles WHERE code IN ('owner', 'manager');
