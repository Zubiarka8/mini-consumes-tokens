# Angular advanced indexing example

An Angular 22 standalone shop, next to the basic [`angular`](../angular)
example:

- `bootstrapApplication` with an `ApplicationConfig`, using
  `provideRouter(routes, withComponentInputBinding())` and
  `provideHttpClient(withInterceptors([authInterceptor]))`.
- Services: `@Injectable({ providedIn: 'root' })` with `inject()`. The cart
  store keeps its state in `signal`/`computed`.
- A functional `CanActivateFn` guard, a `ResolveFn` resolver whose result is
  bound to a `input.required()` component input, and an `HttpInterceptorFn`.
- Lazy routes: `loadChildren` for the product routes and `loadComponent`
  for the admin page.
- Components:
  - `input()`/`output()`;
  - `@for`/`@empty`/`@if` control flow, in an inline template and in a
    `templateUrl` file;
  - `toSignal` over an `HttpClient` observable.

After building `mct-cli`, run with Node 24 or newer:

```sh
node --test code-tests/library-indexing/javascript-typescript/angular-advanced/indexing.test.mjs code-tests/library-indexing/javascript-typescript/angular-advanced/tests/cart-math.test.mjs
```

The cart test runs without installing Angular.
