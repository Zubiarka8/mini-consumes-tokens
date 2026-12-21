import { Component, inject, input } from "@angular/core";
import { formatMoney } from "../../../shared/money.js";
import { validateReturn } from "../../../shared/validation.js";
import { Action, loadResource } from "../core/action";
import { ApiService, rejectIfInvalid } from "../core/api.service";
import { SessionService } from "../core/session.service";
import { FormFieldComponent } from "../shared/form-field.component";
import { StatusComponent } from "../shared/status.component";

interface OrderItem {
  id: number;
  name: string;
  unit_price_cents: number;
  quantity: number;
  returned_quantity: number;
}

interface Order {
  id: number;
  number: string;
  status: string;
  shipping_address: string;
  payment_reference: string;
  coupon_code: string | null;
  subtotal_cents: number;
  discount_cents: number;
  shipping_cents: number;
  total_cents: number;
  refunded_cents: number;
  shipment: { status: string; tracking_number: string | null };
  items: OrderItem[];
  events: { created_at: string; status: string; note: string }[];
  returns: {
    id: number;
    status: string;
    refund_cents: number;
    reason: string;
  }[];
  policy: { version: number; summary: string };
  user_id: number;
}

const NEXT: Record<string, string> = {
  pending: "packed",
  packed: "in_transit",
  in_transit: "delivered",
};

@Component({
  selector: "app-order-detail",
  imports: [FormFieldComponent, StatusComponent],
  templateUrl: "./order-detail.component.html",
})
export class OrderDetailComponent {
  private readonly api = inject(ApiService);
  protected readonly session = inject(SessionService);
  protected readonly money = formatMoney;
  protected readonly next = NEXT;
  // Bound from the :id route parameter (withComponentInputBinding).
  readonly id = input.required<string>();
  protected returnLines: Partial<Record<number, string>> = {};
  protected reason = "";

  protected readonly order = loadResource(() =>
    this.api.request<Order>(`/orders/${this.id()}`),
  );

  protected readonly cancel = new Action(async () => {
    this.order.data.set(
      await this.api.request(`/orders/${this.id()}/cancel`, {
        method: "POST",
        body: {},
      }),
    );
    return "Order cancelled and refunded.";
  });

  protected readonly advance = new Action(async (status: string) => {
    this.order.data.set(
      await this.api.request(`/orders/${this.id()}/shipment`, {
        method: "POST",
        body: { status },
      }),
    );
    return `Shipment marked ${status.replace("_", " ")}.`;
  });

  protected readonly requestReturn = new Action(async () => {
    const order = this.order.data()!;
    const input = { reason: this.reason, quantities: this.returnLines };
    rejectIfInvalid(validateReturn(input, order.items));
    const lines = Object.entries(this.returnLines)
      .filter(([, quantity]) => quantity !== "")
      .map(([itemId, quantity]) => ({ itemId: Number(itemId), quantity }));
    this.order.data.set(
      await this.api.request(`/orders/${this.id()}/returns`, {
        method: "POST",
        body: { lines, reason: this.reason },
      }),
    );
    this.reason = "";
    this.returnLines = {};
    return "Return requested. We will email you once it is reviewed.";
  });
}
