# Spring Boot storefront

A fictional shop that follows [`../../store.md`](../../store.md), built with Spring Boot 4.2.1 (`pom.xml`) on Java 21 or newer (verified on JDK 25). Spring MVC controllers, Thymeleaf templates, Spring Data JPA over an H2 file database with Flyway migrations, Spring Security for authorization and CSRF, and Bootstrap 5.3.8 bundled locally through its WebJar.

## Run

```sh
STORE_SEED_PASSWORD=12345678 ./mvnw spring-boot:run -Dspring-boot.run.arguments=--store.seed=true   # http://localhost:8080
./mvnw spring-boot:run                                                                              # later runs keep ./data
```

`--store.seed=true` loads the same catalog on every run (three categories, twelve products, two plans, four coupons, return policies v1 and v2, four users and one delivered order). Omit `STORE_SEED_PASSWORD` to get a generated all-digit password printed once; a value that is not 8 to 64 digits is refused. Re-running resets the demo passwords. Seeded users: `maria.manager@`, `sam.support@`, `alice@` and `bruno@storefront.example`. Test cards: `4242 4242 4242 4242` succeeds, `4000 0000 0000 0002` is declined. Data lives in `./data` (ignored by git); confirmation emails are written to `./data/mail`.

## Test

`./mvnw test` runs 25 functional tests (`StorefrontTest`) on an in-memory database that is rebuilt and re-seeded before each one: registration and login rules, authorization (401-style redirect, 403, 404), catalog filters, cart limits and merge, favorites, checkout retry and decline rollback, coupons, member pricing, shipment moves and cancellation, partial returns, restock and addresses, plus tests that pin these invariants (and admin page rendering, local-only return redirects, the 99-per-line cart cap on every add, and the last coupon redemption going to exactly one of several parallel checkouts): only the remaining delivered quantity is reserved, an approval refunds and restocks exactly once, approve and reject cannot both win, parallel restocks all land, an order is cancelled once, and after a mix of checkout, cancel, approve and restock the stock equals the sum of its stock movements.

## Layout

| Path | Role |
| --- | --- |
| `web/` | `@Controller` classes per area, `Forms` records with Bean Validation, `GlobalAdvice` for rejected rules |
| `service/` | Business rules: `CartService`, `PricingService`, `CheckoutService`, `ShippingService`, `ReturnService`, `InventoryService`, `AccountService`, `SeedService` |
| `domain/`, `repository/` | JPA entities and Spring Data repositories |
| `config/` | `SecurityConfig` (route rules, password encoder), `SeedRunner` |
| `src/main/resources/templates` | Thymeleaf layout, `fragments.html` (field, error summary, card) and pages |
| `src/main/resources/static` | `css/store.css`, `js/store.js`, photos and `placeholder.svg` |
| `db/migration/V1__storefront.sql` | The schema |

Java has no re-export modules, so the contract's re-export check does not apply. Admin covers orders (search, status filter, shipment advance), products (search, restock), return approve/reject, and read-only coupon and policy lists; it does not create coupons or edit products. A guest cart lives in the HTTP session; a signed-in cart lives in the database. There is no password-change page, so the contract's password-change rule has no screen to apply to.

## Assets

Photos, credits and `placeholder.svg` are the ones used by the Laravel and Flask storefronts (Wikimedia Commons, see [`src/main/resources/static/img/photos/CREDITS.md`](src/main/resources/static/img/photos/CREDITS.md)). Bootstrap comes from `org.webjars:bootstrap:5.3.8` (pinned in `pom.xml`, MIT, served from the jar at `/webjars/`); the WebJar for 5.3.9 did not exist when this was built. `store.js` is shared with Laravel and Flask and applies the same field rules in the browser.

## Official documentation

Spring Boot 4.2: <https://docs.spring.io/spring-boot/4.2/> (web, Thymeleaf, data access, Flyway, security). Spring Framework: <https://docs.spring.io/spring-framework/reference/>. Spring Security: <https://docs.spring.io/spring-security/reference/>. Thymeleaf 3.1: <https://www.thymeleaf.org/doc/tutorials/3.1/usingthymeleaf.html>. Bootstrap 5.3: <https://getbootstrap.com/docs/5.3/>. Context7 exposed no tools in this session, so the publisher documentation and the dependency jars were the reference; the 4.2 docs URL was not fetched, so check it against the pinned version.

## Verification limits

`./mvnw package` passed with all 25 tests. A local Obscura server session (CDP, device-metrics override) loaded the guest catalog, product, cart, login, register and membership pages at 360, 768, 1024, 1440 and 1920 px, and the signed-in profile, orders, order detail, favorites and checkout pages at the same widths: no page-wide horizontal overflow and images within the viewport. At 360 px an empty registration showed the summary and per-field messages, and the navigation toggle opened the five guest links; at 1024 px and above the desktop navigation was visible. All stock and order mutations go through `service/Locks`: return request, then order, then products by ascending id, then the coupon being redeemed, each locked with a repository `for update` query and then refreshed. Checkout takes its product locks through `ProductRepository.lockAll` in id order. Services reload by id under the lock, so a stale entity passed in does not decide anything; read results from the returned entity. Not browser-checked: the admin pages, the return form, the 403 and 404 pages in a browser (the tests cover their status codes), touch target sizes and keyboard order. See [`../../storefront-indexing-audit.md`](../../storefront-indexing-audit.md) for indexing results.
