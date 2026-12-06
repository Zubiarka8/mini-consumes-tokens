import { Component, input, output } from '@angular/core';
import { CurrencyPipe } from '@angular/common';
import { RouterLink } from '@angular/router';
import type { Product } from '../core/product.ts';

@Component({
  selector: 'app-product-card',
  imports: [CurrencyPipe, RouterLink],
  template: `
    <a [routerLink]="['/products', product().id]">{{ product().name }}</a>
    {{ product().priceCents / 100 | currency: 'EUR' }}
    <button (click)="added.emit(product())">Add</button>
  `,
})
export class ProductCardComponent {
  readonly product = input.required<Product>();
  readonly added = output<Product>();
}
