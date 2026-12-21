import { defineStore } from "pinia";
import { api } from "../api/client.js";

export const useCartStore = defineStore("cart", {
  state: () => ({ summary: null, coupon: "", notice: "" }),
  getters: {
    count: (state) =>
      state.summary?.lines.reduce((sum, line) => sum + line.quantity, 0) ?? 0,
  },
  actions: {
    async load() {
      this.summary = await api(
        `/cart${this.coupon ? `?coupon=${encodeURIComponent(this.coupon)}` : ""}`,
      );
    },
    async add(slug, quantity = 1) {
      const { message } = await api("/cart", {
        method: "POST",
        body: { slug, quantity },
      });
      this.notice = message;
      await this.load();
      return message;
    },
    async update(slug, quantity) {
      await api(`/cart/${slug}`, { method: "PUT", body: { quantity } });
      await this.load();
    },
    async remove(slug) {
      await api(`/cart/${slug}`, { method: "DELETE" });
      await this.load();
    },
    async empty() {
      await api("/cart", { method: "DELETE" });
      await this.load();
    },
    async applyCoupon(code) {
      this.coupon = code.trim();
      await this.load();
    },
  },
});
