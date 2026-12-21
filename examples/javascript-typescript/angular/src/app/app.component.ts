import { Component, inject } from "@angular/core";
import { RouterOutlet } from "@angular/router";
import { CartService } from "./core/cart.service";
import { HeaderComponent } from "./shared/header.component";

@Component({
  selector: "app-root",
  imports: [RouterOutlet, HeaderComponent],
  template: `
    <app-header />
    <main
      id="main"
      class="container py-4"
    >
      <router-outlet />
    </main>
    <footer class="container py-4 small text-body-secondary border-top">
      Fictional shop for indexing tests. Product photos:
      <a href="/photos/CREDITS.md">credits and licenses</a>
      .
    </footer>
  `,
})
export class AppComponent {
  constructor() {
    inject(CartService)
      .load()
      .catch(() => {});
  }
}
