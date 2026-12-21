-- Orders whose local confirmation email could not be written; an operator resends them, or the customer retries the same checkout form.
CREATE TABLE pending_confirmations (order_id INTEGER PRIMARY KEY REFERENCES orders(id), email TEXT NOT NULL, error TEXT NOT NULL, created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ','now')));
