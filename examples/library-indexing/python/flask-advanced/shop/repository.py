"""Product queries over a DB-API connection; no Flask import, so it tests alone."""


class ProductRepository:
    def __init__(self, conn):
        self.conn = conn

    def all(self, min_price=0):
        rows = self.conn.execute(
            "SELECT id, name, price_cents FROM product WHERE price_cents >= ? ORDER BY name",
            (min_price,),
        ).fetchall()
        return [dict(row) for row in rows]

    def by_id(self, product_id):
        row = self.conn.execute(
            "SELECT id, name, price_cents FROM product WHERE id = ?", (product_id,)
        ).fetchone()
        return dict(row) if row is not None else None

    def insert(self, name, price_cents):
        cursor = self.conn.execute(
            "INSERT INTO product (name, price_cents) VALUES (?, ?)", (name, price_cents)
        )
        self.conn.commit()
        return self.by_id(cursor.lastrowid)


class UserRepository:
    def __init__(self, conn):
        self.conn = conn

    def by_username(self, username):
        row = self.conn.execute("SELECT * FROM user WHERE username = ?", (username,)).fetchone()
        return dict(row) if row is not None else None

    def by_id(self, user_id):
        row = self.conn.execute("SELECT * FROM user WHERE id = ?", (user_id,)).fetchone()
        return dict(row) if row is not None else None
