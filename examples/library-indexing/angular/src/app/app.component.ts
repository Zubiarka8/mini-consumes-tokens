import { Component } from '@angular/core';
import { ProductsComponent } from './products/products.component';
@Component({ selector: 'app-root', imports: [ProductsComponent], template: '<app-products />' })
export class AppComponent {}
