import { Component, inject } from "@angular/core";
import { Router, RouterLink } from "@angular/router";
import { formatMoney } from "../../../shared/money.js";
import { cardNumberError } from "../../../shared/validation.js";
import { Action, loadResource } from "../core/action";
import { ApiService, rejectIfInvalid } from "../core/api.service";
import { CartService } from "../core/cart.service";
import { FormFieldComponent } from "../shared/form-field.component";
import { StatusComponent } from "../shared/status.component";

interface Address {
  id: number;
  label: string;
  line1: string;
  city: string;
  is_default: boolean;
}

@Component({
  selector: "app-checkout",
  imports: [FormFieldComponent, RouterLink, StatusComponent],
  template: `
    <h1>Checkout</h1>
    <app-status
      [loading]="addresses.loading()"
      [error]="addresses.error()"
    />
    @let list = addresses.data();
    @if (cart.summary(); as summary) {
      @if (!summary.lines.length) {
        <p>
          Your cart is empty.
          <a routerLink="/">Browse the catalog</a>
          .
        </p>
      } @else if (list) {
        <form
          class="col-md-6"
          novalidate
          (submit)="placing.run(); $event.preventDefault()"
        >
          <fieldset class="mb-3">
            <legend class="fs-5">Shipping address</legend>
            @if (!list.length) {
              <p>
                Add an address in
                <a routerLink="/account">your account</a>
                first.
              </p>
            }
            @for (address of list; track address.id) {
              <div class="form-check">
                <input
                  class="form-check-input"
                  type="radio"
                  name="address"
                  [id]="'address-' + address.id"
                  [value]="address.id"
                  [checked]="addressId === address.id"
                  (change)="addressId = address.id"
                />
                <label
                  class="form-check-label"
                  [for]="'address-' + address.id"
                >
                  {{ address.label }}: {{ address.line1 }}, {{ address.city }}
                </label>
              </div>
            }
          </fieldset>
          <app-form-field
            id="checkout-card"
            label="Card number"
            inputmode="numeric"
            [error]="placing.fieldError('card_number')"
            [(value)]="cardNumber"
            (edit)="placing.clearField('card_number')"
          />
          <p>
            Total:
            <strong>{{ money(summary.total_cents) }}</strong>
            @if (summary.coupon) {
              <span>(coupon {{ summary.coupon.code }})</span>
            }
          </p>
          @if (placing.error()) {
            <p
              class="alert alert-danger"
              role="alert"
            >
              {{ placing.error() }}
            </p>
          }
          <button
            class="btn btn-primary"
            type="submit"
            [disabled]="placing.busy() || !addressId"
          >
            {{ placing.busy() ? "Placing order…" : "Place order" }}
          </button>
        </form>
      }
    }
  `,
})
export class CheckoutComponent {
  private readonly api = inject(ApiService);
  private readonly router = inject(Router);
  protected readonly cart = inject(CartService);
  protected readonly money = formatMoney;
  // One key per rendered form: a double submit or a retry after a timeout returns the same order.
  private readonly idempotencyKey = crypto.randomUUID();
  protected addressId: number | null = null;
  protected cardNumber = "4242 4242 4242 4242";

  protected readonly addresses = loadResource(async () => {
    const list = await this.api.request<Address[]>("/addresses");
    this.addressId = list.find((address) => address.is_default)?.id ?? null;
    return list;
  });

  protected readonly placing = new Action(async () => {
    const invalid = cardNumberError(this.cardNumber);
    rejectIfInvalid(invalid ? { card_number: invalid } : {});
    const order = await this.api.request("/checkout", {
      method: "POST",
      body: {
        address_id: this.addressId,
        card_number: this.cardNumber,
        coupon: this.cart.coupon(),
        idempotency_key: this.idempotencyKey,
      },
    });
    this.cart.coupon.set("");
    // The order exists now: a failed cart refresh must not turn it into a checkout error.
    await this.cart.load().catch(() => this.cart.summary.set(null));
    await this.router.navigate(["/orders", order.id]);
  });

  constructor() {
    void this.cart.load();
  }
}
