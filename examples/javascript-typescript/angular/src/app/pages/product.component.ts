import { Component, inject, input } from "@angular/core";
import { RouterLink } from "@angular/router";
import { formatMoney } from "../../../shared/money.js";
import { quantityError, wholeNumber } from "../../../shared/validation.js";
import { Action, loadResource } from "../core/action";
import { ApiService, onField, rejectIfInvalid } from "../core/api.service";
import { CartService } from "../core/cart.service";
import { FavoriteButtonComponent } from "../shared/favorite-button.component";
import { FormFieldComponent } from "../shared/form-field.component";
import { ProductGalleryComponent } from "../shared/product-gallery.component";
import { StatusComponent } from "../shared/status.component";
import type { Product } from "../shared/models";

@Component({
  selector: "app-product",
  imports: [
    RouterLink,
    FavoriteButtonComponent,
    FormFieldComponent,
    ProductGalleryComponent,
    StatusComponent,
  ],
  templateUrl: "./product.component.html",
})
export class ProductComponent {
  private readonly api = inject(ApiService);
  private readonly cart = inject(CartService);
  // Bound from the :slug route parameter (withComponentInputBinding).
  readonly slug = input.required<string>();
  protected quantity = "1";
  protected readonly money = formatMoney;
  protected readonly product = loadResource(() =>
    this.api.request<Product>(`/products/${this.slug()}`),
  );

  protected readonly adding = new Action(() => {
    const invalid = quantityError(this.quantity);
    rejectIfInvalid(invalid ? { quantity: invalid } : {});
    return this.cart
      .add(this.slug(), wholeNumber(this.quantity))
      .catch(onField("quantity", 409));
  });
}
