INSERT INTO roles (id, code) VALUES
    ('d27233ef-c7a8-463f-abb0-2ee00d9c81c7', 'owner'),
    ('d27233ef-c7a8-463f-abb0-2ee00d9c81c8', 'manager'),
    ('d27233ef-c7a8-463f-abb0-2ee00d9c81c9', 'cashier'),
    ('d27233ef-c7a8-463f-abb0-2ee00d9c81ca', 'inventory_clerk')
ON CONFLICT(code) DO NOTHING;

INSERT INTO permissions (code) VALUES
    ('users.read'),
    ('users.create'),
    ('users.update'),
    ('users.disable'),
    ('roles.manage'),
    ('settings.manage'),
    ('products.read'),
    ('products.manage'),
    ('inventory.read'),
    ('inventory.adjust'),
    ('purchases.read'),
    ('purchases.manage'),
    ('pos.sell'),
    ('tables.manage'),
    ('expenses.read'),
    ('expenses.manage'),
    ('reports.sales.read'),
    ('reports.profit.read'),
    ('backup.create'),
    ('backup.restore'),
    ('audit.read');

INSERT INTO role_permissions (role_id, permission)
SELECT roles.id, permissions.code FROM roles CROSS JOIN permissions
WHERE roles.code = 'owner';

INSERT INTO role_permissions (role_id, permission)
SELECT roles.id, permissions.code FROM roles CROSS JOIN permissions
WHERE roles.code = 'manager'
  AND permissions.code IN ('products.read', 'products.manage', 'inventory.read', 'inventory.adjust', 'purchases.read', 'purchases.manage', 'pos.sell', 'tables.manage', 'expenses.read', 'expenses.manage', 'reports.sales.read');

INSERT INTO role_permissions (role_id, permission)
SELECT roles.id, permissions.code FROM roles CROSS JOIN permissions
WHERE roles.code = 'cashier'
  AND permissions.code IN ('pos.sell', 'tables.manage', 'products.read');

INSERT INTO role_permissions (role_id, permission)
SELECT roles.id, permissions.code FROM roles CROSS JOIN permissions
WHERE roles.code = 'inventory_clerk'
  AND permissions.code IN ('products.read', 'inventory.read', 'inventory.adjust', 'purchases.read', 'purchases.manage');
