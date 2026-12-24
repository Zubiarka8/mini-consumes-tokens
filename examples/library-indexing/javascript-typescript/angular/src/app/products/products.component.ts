import { Component, inject } from '@angular/core';
import { FormsModule } from '@angular/forms';
import { ProductService } from '../services/product.service';
import { addToCart, cartTotal } from '../utils/catalog';
import type { CartItem, Product } from '../models/product';

@Component({ selector: 'app-products', imports: [FormsModule], templateUrl: './products.component.html', styleUrl: './products.component.css' })
export class ProductsComponent {
  private service = inject(ProductService);
  query = '';
  cart: CartItem[] = [];
  get products() { return this.service.list(this.query); }
  get total() { return cartTotal(this.cart); }
  add(product: Product) { this.cart = addToCart(this.cart, product); }
}
