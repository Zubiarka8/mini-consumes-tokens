import { Component, inject } from "@angular/core";
import { RouterLink } from "@angular/router";
import { formatMoney } from "../../../shared/money.js";
import {
  couponError,
  quantityError,
  wholeNumber,
} from "../../../shared/validation.js";
import { Action } from "../core/action";
import { ApiError, rejectIfInvalid } from "../core/api.service";
import { CartService } from "../core/cart.service";
import { SessionService } from "../core/session.service";
import { FormFieldComponent } from "../shared/form-field.component";
import { StatusComponent } from "../shared/status.component";

@Component({
  selector: "app-cart",
  imports: [FormFieldComponent, RouterLink, StatusComponent],
  templateUrl: "./cart.component.html",
})
export class CartComponent {
  protected readonly cart = inject(CartService);
  protected readonly session = inject(SessionService);
  protected readonly money = formatMoney;
  protected code = this.cart.coupon();

  protected readonly loading = new Action(() => this.cart.load());

  // Remove and empty failures are shown instead of leaving the cart unchanged without a reason.
  protected readonly removal = new Action<["remove" | "empty", string?]>(
    (kind, slug = "") =>
      kind === "empty" ? this.cart.empty() : this.cart.remove(slug),
  );

  // Any later cart action replaces an earlier removal error.
  private readonly clearRemoval = () => this.removal.error.set("");

  // Line errors are keyed by product slug, so each quantity input carries its own message.
  protected readonly change = new Action(async (slug: string, raw: string) => {
    this.clearRemoval();
    const invalid = quantityError(raw, { min: 0 });
    rejectIfInvalid(invalid ? { [slug]: invalid } : {});
    await this.cart
      .update(slug, wholeNumber(raw))
      .catch((failure: ApiError) => {
        throw new ApiError(failure.message, failure.status, {
          [slug]: failure.details["quantity"] ?? failure.message,
        });
      });
  });

  protected readonly coupon = new Action(async () => {
    this.clearRemoval();
    const invalid = couponError(this.code);
    rejectIfInvalid(invalid ? { coupon: invalid } : {});
    await this.cart.applyCoupon(this.code);
    const summary = this.cart.summary();
    if (summary?.coupon_error) {
      throw new ApiError("The coupon was not applied.", 400, {
        coupon: summary.coupon_error,
      });
    }
    return summary?.coupon ? `Coupon ${summary.coupon.code} applied.` : "";
  });

  constructor() {
    void this.loading.run();
  }

  value(event: Event): string {
    return (event.target as HTMLInputElement).value;
  }
}
