import { inject } from '@angular/core';
import type { ResolveFn } from '@angular/router';
import type { Product } from '../core/product.ts';
import { ProductApi } from './product-api.service.ts';

export const productResolver: ResolveFn<Product> = (route) => {
  return inject(ProductApi).get(route.paramMap.get('id')!);
};
