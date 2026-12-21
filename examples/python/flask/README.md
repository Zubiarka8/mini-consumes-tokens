# Flask storefront

A fictional shop built with Flask 3.1.0 and the standard-library `sqlite3` module: accounts with
roles, catalog search and filters, favorites, inventory ledger, guest and member carts, memberships,
coupons, idempotent checkout, shipment tracking, cancellations, partial returns and refunds.
Payments, shipping and email are simulated in process. It implements the shared contract in
[`../../store.md`](../../store.md) and doubles as an indexing fixture for MCT.

## Run it

Python 3.10 or newer with the pinned packages in `requirements.txt` (tested with Python 3.14).

```sh
cd examples/python/flask
python -m venv .venv && . .venv/bin/activate
python -m pip install -r requirements.txt
flask --app wsgi seed --password 12345678   # creates the schema, then the data; repeatable
flask --app wsgi run --port 8793
```

Open <http://127.0.0.1:8793/>. The database is `store.sqlite3` here, or the path in `STORE_DB_PATH`.
`flask --app wsgi migrate` applies pending `store/migrations/*.sql` files on their own.

Set `STORE_SECRET_KEY` for anything other than a local demo; the default key is public.

## Demo users

`seed` creates these users, all with the demo password you pass (or `STORE_DEMO_PASSWORD`; with
neither it generates 12 digits and prints them once).

| Email                            | Role     | Can                                                          |
| -------------------------------- | -------- | ------------------------------------------------------------ |
| `maria.manager@storefront.example` | manager  | Everything in `/admin/`: stock, shipments, returns, coupons, policies |
| `sam.support@storefront.example`   | support  | View any order and advance shipments                         |
| `alice@storefront.example`         | customer | Shop; owns a delivered sample order that can be returned     |
| `bruno@storefront.example`         | customer | Shop with a Plus membership                                  |

**Demo password policy.** Sign-up and password changes accept 8 to 64 ASCII digits, stored as text so
leading zeros survive. `seed` refuses anything else. Because `seed` resets every demo password, a
database created with an older non-digit password only needs `seed` run again. This is a demo
convenience, not advice for real systems.

Test cards: `4242 4242 4242 4242` succeeds; `4000 0000 0000 0002` is declined.

## Layout

| Path                         | Purpose                                                                |
| ---------------------------- | ---------------------------------------------------------------------- |
| `app.py`, `wsgi.py`          | `create_app()` factory and the WSGI entry point                        |
| `store/views/`               | One blueprint per area; `__init__.py` exports them as `BLUEPRINTS`     |
| `store/services/`            | Business rules; `__init__.py` is the re-export module the views import |
| `store/web.py`               | Session user, role checks, CSRF, per-field error replies               |
| `store/migrations/*.sql`     | Numbered schema scripts applied once each                              |
| `store/templates/`           | Jinja templates; `_forms.html` holds the shared field and error macros |
| `store/static/`              | Bootstrap 5.3.9 (vendored), `store.css`, `store.js`, product photos    |

Checkout runs in one `BEGIN IMMEDIATE` transaction: it locks the products in ascending id order,
reserves stock, writes the order, and charges last, so a decline rolls everything back. The form
carries an idempotency key; a retry returns the first order. The confirmation email is written to
the `outbox` table after commit. SQLite has one writer, so the "lock rows in a fixed order" rule is
met by the write lock plus the ordered reads and updates.

## Forms and errors

Forms use `novalidate`. The server and `store.js` apply the same rules, and messages are written
into the page next to each field (`aria-invalid`, `aria-describedby`, a `role="alert"` summary, focus
on the first invalid field). Editing a field clears its message. A rejected request answers 4xx with
the field map, as HTML or, for clients that send `Accept: application/json`,
`{"errors": {"field": "message"}}`. Login failures all say "Email or password is incorrect."

## Tests

```sh
python -m unittest discover -s tests          # 30 functional + 13 storefront indexing + 1 generic indexing test
```

`tests/test_store.py` covers success and rejection paths, authorization, cart merge, favorites,
checkout retry and decline, inventory, shipment transitions, partial returns and refund math.
The two indexing files copy the project to a temporary directory and need `mct-cli`
(`MCT_CLI=/path/to/mct-cli`, default `target/debug/mct-cli` at the repository root).
`test_indexing.py` is the shared generic fixture and is unchanged; `test_storefront_indexing.py` pins
exact rows for functions, shadowed names, calls, class hierarchy, imports, blueprints and templates.

### Browser checks (Obscura)

```sh
STORE_DB_PATH=/tmp/flask-smoke.sqlite3 flask --app wsgi seed --password 24681357
STORE_DB_PATH=/tmp/flask-smoke.sqlite3 flask --app wsgi run --port 8793
node tests/obscura-smoke.mjs http://127.0.0.1:8793 24681357   # widths and purchase flow
node tests/obscura-forms.mjs http://127.0.0.1:8793 24681357   # invalid, then valid, at 360 px
```

Last run: `obscura-smoke` visited `/products`, `/products/5`, `/favorites`, `/cart`, `/checkout`,
`/account`, `/orders` and `/membership` signed in at 360, 768, 1024, 1440 and 1920 px (40 page
checks) and passed: no horizontal overflow, navigation collapsed below 992 px, content capped at
1140 px, readable text, controls at least 32 px tall, images inside the viewport, tables in a
scroller. It also drove the 360 px menu, login, add to cart and checkout. `obscura-forms` passed 20
checks: empty and malformed register, login and checkout submissions show their text, then succeed.
Not browser-checked: admin pages, the return form, the 403 and 404 pages (functional tests cover them).

## Official documentation

Pinned: Flask 3.1.0 (Werkzeug and Jinja2 are its dependencies), Bootstrap 5.3.9.

- Flask 3.1.x: [application factory](https://flask.palletsprojects.com/en/3.1.x/patterns/appfactories/),
  [blueprints](https://flask.palletsprojects.com/en/3.1.x/blueprints/),
  [templates](https://flask.palletsprojects.com/en/3.1.x/templating/),
  [testing](https://flask.palletsprojects.com/en/3.1.x/testing/),
  [CLI commands](https://flask.palletsprojects.com/en/3.1.x/cli/),
  [error handlers](https://flask.palletsprojects.com/en/3.1.x/errorhandling/)
- [Jinja](https://jinja.palletsprojects.com/en/3.1.x/templates/) and
  [Werkzeug password hashing](https://werkzeug.palletsprojects.com/en/3.1.x/utils/#werkzeug.security.generate_password_hash)
- [Python `sqlite3`](https://docs.python.org/3/library/sqlite3.html) and
  [SQLite partial indexes](https://www.sqlite.org/partialindex.html)
- [Bootstrap 5.3](https://getbootstrap.com/docs/5.3/), vendored locally; see
  `store/static/vendor/bootstrap-5.3.9/PROVENANCE.md`

These were read from the publishers' sites; the Context7 server was not available in this session.

## Images

Eleven products have one or two bundled photos with alt text in `store/static/img/photos/`.
Sources, authors and licenses are in `store/static/img/photos/CREDITS.md`. Products without photos
and failed loads use `store/static/img/placeholder.svg`.

## Not covered

No product editing in the admin (restock, coupon toggle and policy activation only), no email
delivery beyond the `outbox` table, and no password reset. The guest cart lives in the signed
session cookie.
