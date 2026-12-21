# Laravel storefront

A fictional shop that follows [`../../store.md`](../../store.md), built with Laravel 13.48 (`composer.lock`) on PHP 8.4. Eloquent models, one migration, service classes for pricing, cart, checkout, shipping and returns, Blade templates with anonymous components, and Bootstrap 5.3.9 bundled locally.

## Run

```sh
composer install
cp .env.example .env && php artisan key:generate   # only when .env is missing
touch database/database.sqlite && php artisan migrate
STORE_SEED_PASSWORD=12345678 php artisan db:seed   # omit it to get a generated all-digit password, printed once
php artisan serve                                  # http://127.0.0.1:8000
```

Seeded users: `maria.manager@`, `sam.support@`, `alice@` and `bruno@storefront.example`. Test cards: `4242 4242 4242 4242` succeeds, `4000 0000 0000 0002` is declined.

## Test

`php artisan test` runs 18 PHPUnit feature tests on an in-memory SQLite database: catalog filters, registration and login rules, cart limits and merge, favorites, checkout retry and rollback, coupons, order privacy, shipment moves and cancellation, restock, partial return, membership, addresses and seeding.

## Layout

| Path | Role |
| --- | --- |
| `routes/web.php` | Routes, grouped by `guest`, `auth` and `role:` middleware |
| `app/Http/Controllers` | One controller per area; `Admin/DashboardController` for staff |
| `app/Services` | Business rules; `StoreException` carries a message and the field at fault |
| `app/Models`, `app/Policies` | Eloquent models and relations; `OrderPolicy` for ownership |
| `resources/views` | Blade layout, pages and `components/` (`field`, `summary`, `thumb`, `favorite`) |
| `public/` | `css/store.css`, `js/store.js`, bundled Bootstrap and photos |

`bootstrap/app.php` renders any `StoreException` as a redirect back with the message on its field, or as a 422 JSON body. PHP has no re-export modules, so the contract's re-export check does not apply.

## Assets

Photos, credits and `placeholder.svg` are the ones used by the Flask storefront (Wikimedia Commons, see [`public/img/photos/CREDITS.md`](public/img/photos/CREDITS.md)). Bootstrap provenance: [`public/vendor/bootstrap-5.3.9/PROVENANCE.md`](public/vendor/bootstrap-5.3.9/PROVENANCE.md). `store.js` is shared with Flask and applies the same field rules in the browser.

## Official documentation

Laravel 13.x: <https://laravel.com/docs/13.x> (routing, controllers, Blade, validation, Eloquent, migrations, authorization, testing). Context7 exposed no tools in this session, so the pinned docs above were the reference. Bootstrap 5.3: <https://getbootstrap.com/docs/5.3/>.

## Verification limits

An isolated local Obscura CLI session loaded the catalog at 360, 768, 1024, 1440 and 1920 px. At 360 and 768 px the navigation toggle was checked open and closed, with all five guest links visible when open and no horizontal overflow; at 1024 px the desktop navigation was visible. These checks cover the guest catalog, not every page or authenticated navigation. Server-rendered error markup was checked over HTTP with `curl`. See [`../../storefront-indexing-audit.md`](../../storefront-indexing-audit.md) for indexing results and gaps.
