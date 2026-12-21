import { Component, inject } from "@angular/core";
import { Action, loadResource } from "../core/action";
import { ApiService } from "../core/api.service";
import { ProductCardComponent } from "../shared/product-card.component";
import { StatusComponent } from "../shared/status.component";
import type { Product } from "../shared/models";

@Component({
  selector: "app-favorites",
  imports: [ProductCardComponent, StatusComponent],
  template: `
    <h1>Favorites</h1>
    @let list = favorites.data();
    <app-status
      [loading]="favorites.loading() && !list"
      [error]="favorites.error()"
      [empty]="list && !list.length ? 'You have no favorites yet.' : ''"
    />
    @if (list?.length) {
      <div class="grid">
        @for (product of list; track product.slug) {
          <app-product-card
            [product]="product"
            (favoriteChange)="onChange($event)"
          />
        }
      </div>
    }
  `,
})
export class FavoritesComponent {
  private readonly api = inject(ApiService);
  protected readonly favorites = loadResource(() =>
    this.api.request<Product[]>("/favorites"),
  );

  onChange([slug, favorite]: [string, boolean]): void {
    if (!favorite)
      this.favorites.data.update(
        (list) => list?.filter((product) => product.slug !== slug) ?? null,
      );
  }
}
