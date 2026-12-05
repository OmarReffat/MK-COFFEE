# Legacy JSON import

The original MK%20COFFEE.html file is retained byte-for-byte. It stores drinks, beans, invoices, expenses, and openTables under mkcoffee_db_v5 and adds exportDate to explicit JSON backups. MK COFFEE reads only the JSON file selected by an authorized owner. It never reads browser profiles or LocalStorage.

| Collection | Staging key | Preserved information |
| --- | --- | --- |
| Drinks and beans | Exact source name within its collection | Original name, price and optional cost |
| Invoices | Original invoice ID | Historical invoice amount and cost, dated line items, names, prices, quantities, notes, mode and table |
| Expenses | Original numeric ID | Original date and localized time, name and amount |
| Open tables | Positive numeric table label | Held lines, amounts, quantities and notes |

Preview reports per-collection counts and previously imported records. Inputs have an 8 MiB limit and strict required collections and field validation. Dates use the original calendar date and times remain literal because export provides no timezone contract for the localized time string. Monetary values convert exactly to minor units. Quantity precision is six decimal places. Values with excess precision or exponent notation are rejected for review. The importer never recalculates invoice totals. A duplicate key with differing payload rejects the whole operation. Identical records keep deterministic UUIDs across repeated imports.

Before a write, the app publishes and verifies mkcoffee.before-import.mkb. The import and audit event commit together or roll back together. All source domains are staged explicitly in legacy_records pending agreed accounting, unit and open-order mappings. They never contribute to live stock, invoices, cash, or reports. Source files cannot add users or modify permissions.
