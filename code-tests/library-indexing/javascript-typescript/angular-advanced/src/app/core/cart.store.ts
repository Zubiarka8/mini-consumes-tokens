import { Injectable, computed, signal } from '@angular/core';
import type { Product } from './product.ts';
import { totalCents, withProduct, type CartLine } from './cart-math.ts';

@Injectable({ providedIn: 'root' })
export class CartStore {
  private readonly lines = signal<CartLine[]>([]);

  readonly count = computed(() => this.lines().reduce((n, line) => n + line.quantity, 0));
  readonly total = computed(() => totalCents(this.lines()));

  add(product: Product): void {
    this.lines.update((lines) => withProduct(lines, product));
  }
}
