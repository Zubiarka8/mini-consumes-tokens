# Laravel store indexing project

A small Laravel 13 API for MCT, based on the [shared store blueprint](../../../projects/store/README.md).
It exercises framework routes, controller injection, validation, Eloquent
models and relationships, migrations, seeders and database transactions.

## Setup

Requires PHP 8.3 or later, Composer, PDO SQLite and Laravel's required PHP
extensions. In this directory:

```sh
composer install
touch database/database.sqlite
php artisan migrate --seed
php artisan serve
```

There is no lockfile yet; Composer resolves compatible dependency versions on
installation. The API does not require credentials, network services or a
payment provider after dependencies have been installed.

## Use and test

The API is mounted under `/api`:

- `GET /api/products?query=book` searches the catalog.
- `POST /api/orders` accepts `product_id`, `quantity` and the boolean
  `payment_accepted`; it simulates payment and creates a paid order.
- `POST /api/orders/{order}/cancel` cancels a paid order.
- `POST /api/orders/{order}/return` returns a paid order.

Run the feature tests with `vendor/bin/phpunit`. They use an in-memory SQLite
database and cover search, checkout, stock, declined payment, cancellation,
return and repeat transitions. Tests have not been run in the environment where
the example was created because PHP and Composer were unavailable.

## Structure

```text
store/
├── app/Http/Controllers/  # HTTP validation and responses
├── app/Models/            # Eloquent product and order
├── app/Services/          # Checkout and reversal transactions
├── bootstrap/             # Laravel application setup
├── config/                # SQLite configuration
├── database/migrations/   # Store schema
├── database/seeders/      # Sample products
├── public/                # HTTP entry point
├── routes/api.php         # API routes
├── tests/Feature/         # HTTP and database behavior
├── edge_cases/            # Isolated scope, types and inheritance fixture
└── expected-index/        # Hand-written MCT targets
```

Each order contains one product and quantity. Payment and refund are represented
by the order state only; no external charge is made. A return is allowed as
soon as an order is paid. There are no customers, shipping, cart, tax, report,
authentication or authorization. SQLite is for local examples; do not assume
that its locking behavior provides production-grade concurrent reservations.

See [expected-index](expected-index/README.md) for indexing targets and their
verification status. The isolated fixture has also been indexed and inspected;
the expected-index document records what was and was not checked.
