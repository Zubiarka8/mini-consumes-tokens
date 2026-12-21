import { defineStore } from "pinia";
import { api } from "../api/client.js";
import { useCartStore } from "./cart.js";

export const useSessionStore = defineStore("session", {
  state: () => ({ user: null, membership: null, loaded: false }),
  getters: {
    isStaff: (state) => ["support", "manager"].includes(state.user?.role),
    isManager: (state) => state.user?.role === "manager",
  },
  actions: {
    async load(force = false) {
      if (this.loaded && !force) return;
      this.apply(await api("/session"));
      this.loaded = true;
    },
    apply({ user = null, membership = null }) {
      this.user = user;
      this.membership = membership;
    },
    async login(credentials) {
      this.apply(await api("/login", { method: "POST", body: credentials }));
      await useCartStore().load();
    },
    async register(form) {
      this.apply(await api("/register", { method: "POST", body: form }));
      await useCartStore().load();
    },
    async logout() {
      this.apply(await api("/logout", { method: "POST", body: {} }));
      await useCartStore().load();
    },
  },
});
