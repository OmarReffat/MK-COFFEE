"""Read-only business assertions on the synthetic packaged Windows app's database."""

import os
import sqlite3
import sys
from contextlib import closing
from pathlib import Path


state = sys.argv[1]
filename = Path(os.environ["LOCALAPPDATA"]) / "com.mkcoffee.pos" / "mkcoffee.db"

with closing(sqlite3.connect(f"{filename.as_uri()}?mode=ro", uri=True)) as database:
    balances = database.execute("""
        SELECT p.name, s.on_hand, COALESCE((
            SELECT SUM(i.quantity_microunits / 1000000)
            FROM order_items i JOIN orders o ON o.id = i.order_id
            JOIN product_variants v ON v.id = i.variant_id
            WHERE v.product_id = p.id AND o.status = 'open'
        ), 0)
        FROM inventory_items s JOIN products p ON p.id = s.product_id
        ORDER BY p.name
        """).fetchall()
    table_orders = database.execute(
        "SELECT COUNT(*) FROM orders WHERE status = 'open' AND table_id IS NOT NULL"
    ).fetchone()[0]
    assert table_orders == int(state == "reserved"), state
    expected = {
        "reserved": [(2000, 250), (10, 2)],
        "paid": [(1750, 0), (8, 0)],
        "deleted": [(2000, 0), (10, 0)],
        "next": [(2000, 0), (10, 0)],
    }
    assert balances == [
        (name, *quantities)
        for name, quantities in zip(("Synthetic beans", "Synthetic bottles"), expected[state])
    ], state

    invoices = database.execute(
        "SELECT number, status, total_minor FROM invoices WHERE number IS NOT NULL ORDER BY number"
    ).fetchall()
    expected_invoices = {
        "reserved": [],
        "paid": [(1, "paid", 30000)],
        "deleted": [(1, "deleted", 30000)],
        "next": [(1, "deleted", 30000), (2, "paid", 5000)],
    }
    assert invoices == expected_invoices[state], state
    if state in ("deleted", "next"):
        reversals = database.execute("""
            SELECT p.name, t.quantity_delta_microunits
            FROM inventory_transactions t JOIN inventory_items s ON s.id = t.inventory_item_id
            JOIN products p ON p.id = s.product_id WHERE t.kind = 'delete_reversal'
            ORDER BY p.name
            """).fetchall()
        assert reversals == [("Synthetic beans", 250000000), ("Synthetic bottles", 2000000)], state
        assert database.execute(
            "SELECT financial_reversal_minor FROM invoice_admin_events"
        ).fetchall() == [(30000,)], state
print(f"Packaged Windows database verified: {state}")
