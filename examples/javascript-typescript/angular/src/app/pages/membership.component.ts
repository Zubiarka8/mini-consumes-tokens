import { Component, inject } from "@angular/core";
import { RouterLink } from "@angular/router";
import { formatMoney } from "../../../shared/money.js";
import { cardNumberError } from "../../../shared/validation.js";
import { Action, loadResource } from "../core/action";
import { ApiService, rejectIfInvalid } from "../core/api.service";
import { CartService } from "../core/cart.service";
import { SessionService } from "../core/session.service";
import { FormFieldComponent } from "../shared/form-field.component";
import { StatusComponent } from "../shared/status.component";

interface Plan {
  code: string;
  name: string;
  monthly_fee_cents: number;
  discount_percent: number;
  free_shipping: boolean | number;
}

@Component({
  selector: "app-membership",
  imports: [FormFieldComponent, RouterLink, StatusComponent],
  template: `
    <h1>Membership</h1>
    @if (session.membership(); as membership) {
      <p>
        You are a member:
        <strong>{{ membership.name }}</strong>
      </p>
    }
    <app-status
      [loading]="plans.loading()"
      [error]="plans.error()"
    />
    @if (session.user()) {
      <div class="col-md-6">
        <app-form-field
          id="membership-card"
          label="Card number"
          inputmode="numeric"
          [error]="join.fieldError('card_number')"
          [(value)]="cardNumber"
          (edit)="join.clearField('card_number')"
        />
      </div>
      @if (join.error()) {
        <p
          class="alert alert-danger"
          role="alert"
        >
          {{ join.error() }}
        </p>
      }
      @if (join.message()) {
        <p
          class="alert alert-success"
          role="status"
        >
          {{ join.message() }}
        </p>
      }
    }
    <div class="row g-3">
      @for (plan of plans.data(); track plan.code) {
        <section class="col-12 col-md-6">
          <div class="card h-100 p-3">
            <h2>{{ plan.name }}</h2>
            <p class="price">{{ money(plan.monthly_fee_cents) }} / month</p>
            <p>
              {{ plan.discount_percent }}% off every order{{
                plan.free_shipping ? " and free shipping" : ""
              }}
            </p>
            @if (session.user()) {
              <button
                class="btn btn-primary"
                type="button"
                [disabled]="join.busy()"
                (click)="join.run(plan)"
              >
                Join {{ plan.name }}
              </button>
            } @else {
              <a
                class="btn btn-outline-primary"
                routerLink="/login"
                [queryParams]="{ next: '/membership' }"
              >
                Log in to join
              </a>
            }
          </div>
        </section>
      }
    </div>
  `,
})
export class MembershipComponent {
  private readonly api = inject(ApiService);
  private readonly cart = inject(CartService);
  protected readonly session = inject(SessionService);
  protected readonly money = formatMoney;
  protected cardNumber = "4242 4242 4242 4242";
  protected readonly plans = loadResource(() =>
    this.api.request<Plan[]>("/plans"),
  );

  protected readonly join = new Action(async (plan: Plan) => {
    const invalid = cardNumberError(this.cardNumber);
    rejectIfInvalid(invalid ? { card_number: invalid } : {});
    const membership = await this.api.request("/membership", {
      method: "POST",
      body: { plan: plan.code, card_number: this.cardNumber },
    });
    this.session.apply({ user: this.session.user(), membership });
    await this.cart.load();
    return `Welcome to ${plan.name}!`;
  });
}
