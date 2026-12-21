import { Component, inject } from "@angular/core";
import { DatePipe } from "@angular/common";
import { RouterLink } from "@angular/router";
import { formatMoney } from "../../../shared/money.js";
import { loadResource } from "../core/action";
import { ApiService } from "../core/api.service";
import { StatusComponent } from "../shared/status.component";

interface OrderSummary {
  id: number;
  number: string;
  email: string;
  created_at: string;
  total_cents: number;
  shipment_status: string;
}

@Component({
  selector: "app-orders",
  imports: [DatePipe, RouterLink, StatusComponent],
  template: `
    <h1>Your orders</h1>
    @let list = orders.data();
    <app-status
      [loading]="orders.loading()"
      [error]="orders.error()"
      [empty]="list && !list.length ? 'You have no orders yet.' : ''"
    />
    @if (list?.length) {
      <ul class="list-group">
        @for (order of list; track order.id) {
          <li class="list-group-item">
            <a [routerLink]="['/orders', order.id]">{{ order.number }}</a>
            — {{ order.created_at | date: "mediumDate" }} —
            {{ money(order.total_cents) }} —
            <span class="badge text-bg-secondary">
              {{ order.shipment_status.replace("_", " ") }}
            </span>
          </li>
        }
      </ul>
    }
  `,
})
export class OrdersComponent {
  private readonly api = inject(ApiService);
  protected readonly money = formatMoney;
  protected readonly orders = loadResource(() =>
    this.api.request<OrderSummary[]>("/orders"),
  );
}
