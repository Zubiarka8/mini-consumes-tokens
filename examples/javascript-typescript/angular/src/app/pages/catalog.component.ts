import { Component, computed, inject } from "@angular/core";
import { toSignal } from "@angular/core/rxjs-interop";
import { ActivatedRoute, Router, RouterLink } from "@angular/router";
import { ApiService, queryString } from "../core/api.service";
import { loadResource } from "../core/action";
import { ProductCardComponent } from "../shared/product-card.component";
import { StatusComponent } from "../shared/status.component";
import type { Category, Product, ProductPage } from "../shared/models";

const DEFAULTS: Record<string, string> = {
  q: "",
  category: "",
  in_stock: "",
  sort: "name",
  page: "1",
};

@Component({
  selector: "app-catalog",
  imports: [RouterLink, ProductCardComponent, StatusComponent],
  templateUrl: "./catalog.component.html",
})
export class CatalogComponent {
  private readonly api = inject(ApiService);
  private readonly router = inject(Router);
  private readonly query = toSignal(inject(ActivatedRoute).queryParamMap);

  // The URL is the single source of truth for catalog filters, so results are shareable.
  protected readonly filters = computed(() => {
    const params = this.query();
    return Object.fromEntries(
      Object.entries(DEFAULTS).map(([key, fallback]) => [
        key,
        params?.get(key) ?? fallback,
      ]),
    );
  });
  protected readonly categories = loadResource(() =>
    this.api.request<Category[]>("/categories"),
  ).data;
  protected readonly products = loadResource(() =>
    this.api.request<ProductPage>(`/products${queryString(this.filters())}`),
  );

  update(changes: Record<string, string>): void {
    const next = { ...this.filters(), page: "1", ...changes };
    const queryParams = Object.fromEntries(
      Object.entries(next).filter(
        ([key, value]) => value && value !== DEFAULTS[key],
      ),
    );
    void this.router.navigate(["/"], { queryParams });
  }

  search(event: Event, term: string): void {
    event.preventDefault();
    this.update({ q: term.trim() });
  }

  onFavorite([slug, favorite]: [string, boolean]): void {
    const page = this.products.data();
    if (page) {
      page.items = page.items.map((item: Product) =>
        item.slug === slug ? { ...item, favorite } : item,
      );
    }
  }
}
