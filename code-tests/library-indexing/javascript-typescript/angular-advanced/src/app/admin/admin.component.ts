import { Component, inject } from '@angular/core';
import { CurrencyPipe } from '@angular/common';
import { CartStore } from '../core/cart.store.ts';

@Component({
  selector: 'app-admin',
  imports: [CurrencyPipe],
  template: `<p>{{ cart.count() }} items, {{ cart.total() / 100 | currency: 'EUR' }}</p>`,
})
export class AdminComponent {
  protected readonly cart = inject(CartStore);
}
