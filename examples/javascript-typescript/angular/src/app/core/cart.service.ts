import { Injectable, computed, inject, signal } from "@angular/core";
import { ApiService } from "./api.service";

export interface CartLine {
  slug: string;
  name: string;
  quantity: number;
  stock: number;
  unit_price_cents: number;
}

export interface CartSummary {
  lines: CartLine[];
  subtotal_cents: number;
  member_discount_cents: number;
  coupon_discount_cents: number;
  shipping_cents: number;
  total_cents: number;
  coupon: { code: string } | null;
  coupon_error?: string;
}

@Injectable({ providedIn: "root" })
export class CartService {
  private readonly api = inject(ApiService);

  readonly summary = signal<CartSummary | null>(null);
  readonly coupon = signal("");
  readonly count = computed(
    () =>
      this.summary()?.lines.reduce((sum, line) => sum + line.quantity, 0) ?? 0,
  );

  async load(): Promise<void> {
    const coupon = this.coupon();
    this.summary.set(
      await this.api.request(
        `/cart${coupon ? `?coupon=${encodeURIComponent(coupon)}` : ""}`,
      ),
    );
  }

  async add(slug: string, quantity = 1): Promise<string> {
    const { message } = await this.api.request("/cart", {
      method: "POST",
      body: { slug, quantity },
    });
    await this.load();
    return message;
  }

  async update(slug: string, quantity: number): Promise<void> {
    await this.api.request(`/cart/${slug}`, {
      method: "PUT",
      body: { quantity },
    });
    await this.load();
  }

  async remove(slug: string): Promise<void> {
    await this.api.request(`/cart/${slug}`, { method: "DELETE" });
    await this.load();
  }

  async empty(): Promise<void> {
    await this.api.request("/cart", { method: "DELETE" });
    await this.load();
  }

  async applyCoupon(code: string): Promise<void> {
    this.coupon.set(code.trim());
    await this.load();
  }
}
