import { Component, inject, input } from '@angular/core';
import { CurrencyPipe } from '@angular/common';
import { CartStore } from '../core/cart.store.ts';
import type { Product } from '../core/product.ts';

@Component({
  selector: 'app-product-detail',
  imports: [CurrencyPipe],
  template: `
    @if (product(); as product) {
      <h1>{{ product.name }}</h1>
      <p>{{ product.priceCents / 100 | currency: 'EUR' }}</p>
      <button (click)="cart.add(product)">Add to cart</button>
    }
  `,
})
export class ProductDetailComponent {
  /** Bound from the resolver through withComponentInputBinding(). */
  readonly product = input.required<Product>();
  protected readonly cart = inject(CartStore);
}
