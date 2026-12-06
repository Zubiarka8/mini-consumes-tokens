import { Component, inject } from '@angular/core';
import { RouterLink, RouterOutlet } from '@angular/router';
import { CartStore } from './core/cart.store.ts';

@Component({
  selector: 'app-root',
  imports: [RouterLink, RouterOutlet],
  template: `
    <header><a routerLink="/">Shop</a> {{ cart.count() }} items</header>
    <router-outlet />
  `,
})
export class AppComponent {
  protected readonly cart = inject(CartStore);
}
