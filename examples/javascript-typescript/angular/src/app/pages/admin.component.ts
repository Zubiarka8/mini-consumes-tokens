import { Component, inject, signal } from "@angular/core";
import { RouterLink } from "@angular/router";
import { formatMoney } from "../../../shared/money.js";
import {
  RESTOCK_MAX,
  SHIPMENT_STATUSES,
  validateOrderFilter,
  validateRestock,
  wholeNumber,
} from "../../../shared/validation.js";
import { Action, loadResource } from "../core/action";
import {
  ApiService,
  onField,
  queryString,
  rejectIfInvalid,
} from "../core/api.service";
import { SessionService } from "../core/session.service";
import { FormFieldComponent } from "../shared/form-field.component";
import { StatusComponent } from "../shared/status.component";

interface AdminOrder {
  id: number;
  number: string;
  email: string;
  total_cents: number;
  shipment_status: string;
}

interface PendingReturn {
  id: number;
  order_id: number;
  number: string;
  refund_cents: number;
  reason: string;
}

@Component({
  selector: "app-admin",
  imports: [FormFieldComponent, RouterLink, StatusComponent],
  templateUrl: "./admin.component.html",
})
export class AdminComponent {
  private readonly api = inject(ApiService);
  protected readonly session = inject(SessionService);
  protected readonly money = formatMoney;
  protected readonly statuses: string[] = SHIPMENT_STATUSES;
  protected readonly restockMax = RESTOCK_MAX;
  protected q = "";
  protected status = "";
  protected restockForm = { slug: "", quantity: "5" };
  // Reloads the order list whenever the applied filter changes.
  private readonly applied = signal({ q: "", status: "" });

  protected readonly orders = loadResource(() =>
    this.api.request<AdminOrder[]>(`/orders${queryString(this.applied())}`),
  );
  protected readonly returns = loadResource(() =>
    this.session.isManager()
      ? this.api.request<PendingReturn[]>("/admin/returns")
      : Promise.resolve([]),
  );

  protected readonly filter = new Action(async () => {
    rejectIfInvalid(validateOrderFilter({ q: this.q, status: this.status }));
    this.applied.set({ q: this.q, status: this.status });
  });

  protected readonly restock = new Action(async () => {
    rejectIfInvalid(validateRestock(this.restockForm));
    const result = await this.api
      .request(
        `/admin/products/${encodeURIComponent(this.restockForm.slug.trim())}/restock`,
        {
          method: "POST",
          body: { quantity: wholeNumber(this.restockForm.quantity) },
        },
      )
      .catch(onField("slug", 404));
    return `${result.slug} now has ${result.stock} in stock.`;
  }, true);

  protected readonly decide = new Action(
    async (id: number, decision: string) => {
      const result = await this.api.request(`/admin/returns/${id}`, {
        method: "POST",
        body: { decision },
      });
      await this.returns.reload();
      return `Return #${result.id} ${result.status}.`;
    },
  );
}
