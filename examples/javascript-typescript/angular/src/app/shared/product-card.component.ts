import { Component, input, output } from "@angular/core";
import { RouterLink } from "@angular/router";
import { formatMoney } from "../../../shared/money.js";
import { FavoriteButtonComponent } from "./favorite-button.component";
import { ProductImageComponent } from "./product-image.component";
import type { Product } from "./models";

@Component({
  selector: "app-product-card",
  imports: [RouterLink, FavoriteButtonComponent, ProductImageComponent],
  template: `
    <article class="card h-100">
      <a
        class="stretched-link-wrap"
        [routerLink]="['/products', product().slug]"
      >
        <app-product-image
          class="card-img-top"
          [image]="product().images[0]"
        />
        <h3 class="card-title h5 px-3 pt-3 mb-1">{{ product().name }}</h3>
      </a>
      <div class="card-body pt-0">
        <p class="fw-semibold mb-2">{{ money(product().price_cents) }}</p>
        <p class="card-text text-body-secondary">{{ product().description }}</p>
        @if (product().members_only) {
          <span class="badge text-bg-info me-1">Members only</span>
        }
        @if (!product().stock) {
          <span class="badge text-bg-secondary">Out of stock</span>
        }
      </div>
      <div class="card-footer bg-transparent">
        <app-favorite-button
          [slug]="product().slug"
          [favorite]="product().favorite"
          (changed)="favoriteChange.emit([product().slug, $event])"
        />
      </div>
    </article>
  `,
})
export class ProductCardComponent {
  readonly product = input.required<Product>();
  readonly favoriteChange = output<[string, boolean]>();
  protected readonly money = formatMoney;
}
