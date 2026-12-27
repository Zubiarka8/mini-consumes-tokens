import os

import click
from flask.cli import with_appcontext

from .db import get_db, migrate
from .errors import StoreError
from .seed import make_password, seed


@click.command("migrate")
@with_appcontext
def migrate_command() -> None:
    """Apply pending database migrations."""
    applied = migrate(get_db())
    click.echo(f"Applied: {', '.join(applied)}" if applied else "Database is up to date.")


@click.command("seed")
@click.option(
    "--password", help="Demo password: 8-64 digits (else STORE_DEMO_PASSWORD, else generated)."
)
@with_appcontext
def seed_command(password: str | None) -> None:
    """Load the fictional catalog, users, coupons, policies and a delivered sample order."""
    try:
        password, generated = make_password(password or os.environ.get("STORE_DEMO_PASSWORD"))
    except StoreError as error:
        raise click.UsageError(error.message) from error
    db = get_db()
    migrate(db)
    number = seed(db, password)
    click.echo(f"Seeded the store and order {number}.")
    if generated:
        click.echo(f"Generated demo password (shown once): {password}")


def register(app) -> None:
    app.cli.add_command(migrate_command)
    app.cli.add_command(seed_command)
