from werkzeug.security import check_password_hash, generate_password_hash

from ..errors import StoreError
from ..models import User
from ..validation import email_error, password_error, required

GENERIC_LOGIN_ERROR = "Email or password is incorrect."


def as_user(row) -> User | None:
    return User(row["id"], row["email"], row["name"], row["role"]) if row else None


def get_user(db, user_id: int) -> User | None:
    return as_user(db.execute("SELECT * FROM users WHERE id = ?", (user_id,)).fetchone())


def create_user(db, email: str, name: str, password: str, role: str = "customer") -> int:
    email = email.strip().lower()
    errors = {
        "email": email_error(email),
        "name": required(name, "your name"),
        "password": password_error(password),
    }
    errors = {field: message for field, message in errors.items() if message}
    if errors:
        raise StoreError("Fix the highlighted fields.", field=next(iter(errors)))
    if db.execute("SELECT 1 FROM users WHERE email = ?", (email,)).fetchone():
        raise StoreError("An account with this email already exists.", field="email")
    return db.execute(
        "INSERT INTO users (email, name, role, password_hash) VALUES (?, ?, ?, ?)",
        (email, name.strip(), role, generate_password_hash(password)),
    ).lastrowid


def authenticate(db, email: str, password: str) -> User | None:
    """Unknown account and wrong password are indistinguishable to the caller."""
    row = db.execute("SELECT * FROM users WHERE email = ?", (email.strip().lower(),)).fetchone()
    if row is None or not check_password_hash(row["password_hash"], password):
        return None
    return as_user(row)


def set_password(db, user_id: int, password: str) -> None:
    db.execute(
        "UPDATE users SET password_hash = ? WHERE id = ?",
        (generate_password_hash(password), user_id),
    )


def add_address(
    db,
    user_id: int,
    label: str,
    full_name: str,
    line1: str,
    city: str,
    postal_code: str,
    country: str = "ES",
) -> int:
    first = db.execute("SELECT 1 FROM addresses WHERE user_id = ?", (user_id,)).fetchone() is None
    return db.execute(
        "INSERT INTO addresses (user_id, label, full_name, line1, city, postal_code, country, "
        "is_default) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        (user_id, label, full_name, line1, city, postal_code, country, int(first)),
    ).lastrowid


def make_default(db, user_id: int, address_id: int) -> None:
    """Moves the default in one statement so exactly one address holds it."""
    owned = db.execute(
        "SELECT 1 FROM addresses WHERE id = ? AND user_id = ?", (address_id, user_id)
    ).fetchone()
    if owned is None:
        raise StoreError("Address not found.", field="address")
    # Clear first: the partial unique index would reject two defaults even mid-statement.
    db.execute("UPDATE addresses SET is_default = 0 WHERE user_id = ?", (user_id,))
    db.execute("UPDATE addresses SET is_default = 1 WHERE id = ?", (address_id,))
