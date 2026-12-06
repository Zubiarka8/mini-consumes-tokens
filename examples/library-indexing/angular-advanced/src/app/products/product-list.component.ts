import { Component, inject } from '@angular/core';
import { toSignal } from '@angular/core/rxjs-interop';
import { CartStore } from '../core/cart.store.ts';
import { ProductApi } from './product-api.service.ts';
import { ProductCardComponent } from './product-card.component.ts';

@Component({
  selector: 'app-product-list',
  imports: [ProductCardComponent],
  templateUrl: './product-list.component.html',
})
export class ProductListComponent {
  protected readonly cart = inject(CartStore);
  protected readonly products = toSignal(inject(ProductApi).list(), { initialValue: [] });
}
