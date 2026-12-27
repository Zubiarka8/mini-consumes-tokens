import type { Routes } from '@angular/router';
import { ProductDetailComponent } from './product-detail.component.ts';
import { ProductListComponent } from './product-list.component.ts';
import { productResolver } from './product.resolver.ts';

export const PRODUCT_ROUTES: Routes = [
  { path: '', component: ProductListComponent },
  { path: ':id', component: ProductDetailComponent, resolve: { product: productResolver } },
];
