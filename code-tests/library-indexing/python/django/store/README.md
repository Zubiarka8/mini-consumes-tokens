# Django storefront

A fictional shop built with Django 5.2 LTS: accounts with roles, catalog search, inventory, guest
and member carts, favorites, premium memberships, coupons, idempotent checkout, shipment tracking,
cancellations, partial returns and refunds. Payments, shipping and email are simulated locally. It
implements the shared contract in [`../../../store.md`](../../../store.md) and doubles as an indexing
fixture for MCT.

## Run it

Python 3.10–3.13 with Django 5.2.20 (`requirements.txt`). Tested with Python 3.11.

```sh
cd code-tests/library-indexing/python/django/store
python -m venv .venv && . .venv/bin/activate
python -m pip install -r requirements.txt
python manage.py migrate
python manage.py seed_store --password "choose-a-local-password"   # repeatable
DJANGO_DEBUG=1 python manage.py runserver 127.0.0.1:8000
```

Open <http://127.0.0.1:8000/>. `DJANGO_DEBUG=1` lets `runserver` serve static files; without it you
get the production-style 403/404 pages but no CSS or images. The database is `db.sqlite3` here, or
the path in `STORE_DB_PATH`.

## Demo users and roles

`seed_store` creates these users, all with the password you pass (or `STORE_DEMO_PASSWORD`; if
neither is set it prints a random one once):

| User            | Role                              | Can                                                                             |
| --------------- | --------------------------------- | ------------------------------------------------------------------------------- |
| `maria.manager` | Store manager (superuser)         | Everything in `/admin/`: catalog, restock, shipments, returns, refunds, coupons |
| `sam.support`   | Support agent (staff)             | View any order, advance shipments from the order page or admin                  |
| `alice`         | Customer                          | Shop; owns a delivered sample order that can be returned                        |
| `bruno`         | Customer with the Plus membership | 10% off, free shipping, members-only products and the `PLUS15` coupon           |

Coupons: `WELCOME10` (10%), `PLUS15` (members), `BIG20` (20 off from 100), `EXPIRED5` (expired).
Cards ending in `0002` are declined; any other 12–19 digit number is accepted. Nothing leaves the
machine.

## Layout

| Path          | Responsibility                                                                                                                                                                               |
| ------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `config/`     | Settings, root URLs, WSGI/ASGI, `Server-Timing` middleware                                                                                                                                   |
| `accounts/`   | `Profile` roles, `Address`, registration, `permissions.py` (role and ownership checks)                                                                                                       |
| `products/`   | Catalog models, `services.py` (search, filters, pagination), `pricing.py` and the `eur` template filter, `inventory.py` (locked stock moves), favorites                                      |
| `promotions/` | Membership plans, coupons, `rules.py` (eligibility and price quotes)                                                                                                                         |
| `orders/`     | Cart, checkout, `payments.py` (simulated gateway), `shipping.py` (state machine), `returns.py` (versioned policy, refunds), `workflows.py` (re-exports), admin actions, `seed_store` command |
| `templates/`  | Base layout, login, 403 and 404 pages                                                                                                                                                        |
| `app.py`      | Tiny route module                                                                                                                                                                            |

Checkout runs in one transaction: rows are locked in id order, stock is reserved, the simulated card
is charged last, so a decline rolls everything back. The hidden idempotency key makes a resubmitted
checkout return the first order without charging again. Each order keeps the return policy version
active when it was placed.

## Styling

[Bootstrap 5.3.9](https://getbootstrap.com/docs/5.3/) is vendored under `products/static/vendor/bootstrap-5.3.9/`: `bootstrap.min.css` and its MIT `LICENSE`, unmodified. [`PROVENANCE.md`](products/static/vendor/bootstrap-5.3.9/PROVENANCE.md) records the npm tarball URL, its integrity and SHA-256, the CSS SHA-256 and the update steps. Django's staticfiles serves it with the app CSS. There is no CDN, and nothing to install beyond `requirements.txt`.

- **Layout and navigation:** `templates/base.html` has a dark `navbar navbar-expand-lg` and a skip
  link. Below 992 px the links sit behind a toggler. The small `products/js/nav.js` sets
  `aria-expanded` and `show`, so the Bootstrap JS bundle is not used. Without JavaScript, the
  `no-js` class keeps the menu expanded.
- **Forms:** `FORM_RENDERER = TemplatesSetting` and `django.forms` in `INSTALLED_APPS` let
  `templates/django/forms/widgets/attrs.html` override Django 5.2's widget attrs template. It adds
  `form-control`, `form-select` or `form-check-input` to every widget without a class, so `{{
form.as_p }}` and the form classes stay unchanged. Buttons use `btn` variants, and errors use
  `alert`.
- **Cards and tables:** product, favorite, plan and detail cards use `card card-body`. Card photos
  keep a 16:10 crop and their `width`/`height` attributes. Every table sits in `table-responsive`.
- **App CSS:** `products/css/store.css` keeps only the card grid, `as_p` label and help-text
  spacing, filters, the quote list, the gallery and a 64 rem `.container` cap.
- **Credits:** the footer links the [photo credits and
  licenses](products/static/products/img/photos/CREDITS.md).

## Responsive check

`tests/obscura-smoke.mjs` (Node 24+, not part of `manage.py test`) drives the site through Obscura
over CDP. Static files need `DJANGO_DEBUG=1` with `runserver`.

```sh
export STORE_DB_PATH=/tmp/django-smoke.sqlite3
python manage.py migrate && python manage.py seed_store --password smoke-pass
DJANGO_DEBUG=1 python manage.py runserver 127.0.0.1:8792 --noreload
node tests/obscura-smoke.mjs http://127.0.0.1:8792 smoke-pass   # needs `obscura` on PATH
```

- **Purchase flow at 360 CSS px, through the real pages:**
  1. The menu is collapsed, and the toggler opens it (`aria-expanded="true"`).
  2. The menu's "Log in" link loads `/login/`.
  3. Logging in as `alice` through the form puts her name in the header.
  4. "Add to cart" on `/products/enamel-mug/` makes the header read `Cart (1)`.
  5. After the width pass, `/checkout/` has the default address preselected. The card field gets
     `4242 4242 4242 4242`, and "Place order" lands on `/orders/<number>/` with the confirmation
     message. That page fits 360 px.
- **Widths 360, 768, 1024, 1440 and 1920 CSS px**, on `/products/`, `/products/enamel-mug/`,
  `/products/favorites/`, `/cart/`, `/checkout/`, `/account/`, `/orders/` and `/memberships/`, all
  signed in. Each page and width is checked for:
  - no page-level horizontal overflow;
  - toggler and collapsed menu below 992 px, inline menu from 992 px;
  - `main` at most 1152 px wide (the cap makes it 1024 px);
  - text at least 12 px;
  - header and `main` controls at least 32 px tall, except checkboxes and radios;
  - images inside the viewport, and tables inside a scroller;
  - a visible focus style on the first button;
  - six catalog cards, and the cart line present.
- **Result on 2026-12-25 (Django 5.2.20, Python 3.11 venv):** all 40 page checks and all 9 flow
  steps pass. The server log showed no 4xx or 5xx responses during the run.

Limits:

- Obscura is not Chromium.
- Values are set from script and buttons are clicked with `click()`. Real key presses, Tab order and
  the skip link were not driven, and the focus probe only shows that a focus style exists.
- No screenshots are kept.
- The no-JavaScript menu fallback was not run in a browser.
- Not covered by the browser run:
  - order detail at widths other than 360 px;
  - register, address editing, Django admin and the return form;
  - signed-out pages at the wider widths;
  - declined card and cancel (the Django tests cover those).

## Format

Black formats the Python, isort orders the imports (one name per line once there are two or more) and djlint formats the templates; all read `pyproject.toml`, and
`requirements-dev.txt` pins them. Templates use one attribute per line, and every form field and
button sits on its own line.

```sh
python -m pip install -r requirements-dev.txt
isort .
black .
djlint . --reformat
isort --check . && black --check . && djlint . --check
```

## Tests

```sh
python manage.py test                       # 34 tests
MCT_CLI=../../../../../target/debug/mct-cli python -m unittest discover -s tests -p test_indexing.py
```

Build the CLI first with `cargo build -p mct-cli` at the repository root. The indexing test copies
the project to a temporary directory, indexes the copy and checks exact definitions, signatures,
scopes, calls, hierarchy and import edges.

## Known indexing gaps

`KnownGapTests` pins how these behave today; a fix in MCT will make them fail on purpose.

| Case                                                                                              | Today                                 | Intended                            |
| ------------------------------------------------------------------------------------------------- | ------------------------------------- | ----------------------------------- |
| Call through a re-export (`views.checkout` → `workflows.place_order`)                             | `unresolved`                          | Resolved to `orders/checkout.py:63` |
| `from .x import y` names in `orders/workflows.py`                                                 | Only `__all__` is a symbol            | Re-exported names listed            |
| `render(request, "products/list.html")`                                                           | No edge to the template               | View → template dependency          |
| `from . import signals` in two apps                                                               | `ambiguous`                           | Each app's own `signals.py`         |
| `{{ price\|eur }}` in a template                                                                  | No reference to the filter            | Template → filter reference         |
| `products/templates/products/detail.html`                                                         | Syntax error reported at line 15      | Parses cleanly                      |
| Classes and functions Django reaches by convention (admin, settings strings, receivers, commands) | Dead-code candidates                  | Not reported                        |
| `line.save()` on a `CartItem`                                                                     | `ambiguous`, guessed as `Coupon.save` | Django's `Model.save` (external)    |
| Base classes from Django (`QuerySet`, `UserCreationForm`)                                         | `unresolved`                          | `external` to Django                |

Product photos are freely licensed images from Wikimedia Commons, resized and bundled locally;
authors and licenses are in
[`products/static/products/img/photos/CREDITS.md`](products/static/products/img/photos/CREDITS.md).
The product page has a photo gallery (`?image=N`, out-of-range values show the first photo).
Products without a photo (the copper saucepan, for which no suitable free photo was found) fall back
to `products/img/icon.svg` with descriptive alt text.

## Official documentation

Pinned: Django 5.2.20 (`requirements.txt`), the newest 5.2 LTS release on PyPI as of 2026-12-16.
Links are for the 5.2 series:

- Bootstrap 5.3: [download and
  contents](https://getbootstrap.com/docs/5.3/getting-started/download/),
  [navbar](https://getbootstrap.com/docs/5.3/components/navbar/),
  [cards](https://getbootstrap.com/docs/5.3/components/card/), [form
  controls](https://getbootstrap.com/docs/5.3/forms/form-control/),
  [select](https://getbootstrap.com/docs/5.3/forms/select/), [responsive
  tables](https://getbootstrap.com/docs/5.3/content/tables/#responsive-tables), [visually
  hidden](https://getbootstrap.com/docs/5.3/helpers/visually-hidden/),
  [license](https://github.com/twbs/bootstrap/blob/v5.3.9/LICENSE)
- Django 5.2 forms and static files: [form renderers and overriding built-in widget
  templates](https://docs.djangoproject.com/en/5.2/ref/forms/renderers/),
  [`TemplatesSetting`](https://docs.djangoproject.com/en/5.2/ref/forms/renderers/#templatessetting),
  [managing static files](https://docs.djangoproject.com/en/5.2/howto/static-files/)
- Docs checked through the Context7 CLI: `/twbs/bootstrap/v5.3.8` for the navbar collapse markup
  (5.3.9 is not indexed; it is a patch release with the same markup). A Context7 query for the
  Django 5.2 renderer docs returned nothing, so the Django links come straight from
  docs.djangoproject.com.
- [Django 5.2 documentation](https://docs.djangoproject.com/en/5.2/) and [5.2.20 release
  notes](https://docs.djangoproject.com/en/5.2/releases/5.2.20/)
- [Models](https://docs.djangoproject.com/en/5.2/topics/db/models/),
  [constraints](https://docs.djangoproject.com/en/5.2/ref/models/constraints/),
  [migrations](https://docs.djangoproject.com/en/5.2/topics/migrations/) and
  [transactions](https://docs.djangoproject.com/en/5.2/topics/db/transactions/)
- [Authentication](https://docs.djangoproject.com/en/5.2/topics/auth/default/),
  [forms](https://docs.djangoproject.com/en/5.2/topics/forms/) and
  [signals](https://docs.djangoproject.com/en/5.2/topics/signals/)
- [Admin](https://docs.djangoproject.com/en/5.2/ref/contrib/admin/), [management
  commands](https://docs.djangoproject.com/en/5.2/howto/custom-management-commands/), [static
  files](https://docs.djangoproject.com/en/5.2/howto/static-files/) and
  [testing](https://docs.djangoproject.com/en/5.2/topics/testing/)
