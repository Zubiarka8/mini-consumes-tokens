import { Injectable } from '@angular/core';
import { PRODUCTS } from '../data/products';
import { filterProducts } from '../utils/catalog';

@Injectable({ providedIn: 'root' })
export class ProductService {
  list(query = '') { return filterProducts(PRODUCTS, query); }
}
