import { Injectable, computed, inject, signal } from "@angular/core";
import { ApiService } from "./api.service";
import { CartService } from "./cart.service";

export interface User {
  id: number;
  name: string;
  email: string;
  role: "customer" | "support" | "manager";
}

export interface Membership {
  name: string;
  expires_at: string;
}

interface SessionPayload {
  user?: User | null;
  membership?: Membership | null;
}

@Injectable({ providedIn: "root" })
export class SessionService {
  private readonly api = inject(ApiService);
  private readonly cart = inject(CartService);
  private loaded = false;

  readonly user = signal<User | null>(null);
  readonly membership = signal<Membership | null>(null);
  readonly isStaff = computed(() =>
    ["support", "manager"].includes(this.user()?.role ?? ""),
  );
  readonly isManager = computed(() => this.user()?.role === "manager");

  async load(force = false): Promise<void> {
    if (this.loaded && !force) return;
    this.apply(await this.api.request<SessionPayload>("/session"));
    this.loaded = true;
  }

  apply({ user = null, membership = null }: SessionPayload): void {
    this.user.set(user);
    this.membership.set(membership);
  }

  async login(credentials: { email: string; password: string }): Promise<void> {
    this.apply(
      await this.api.request("/login", { method: "POST", body: credentials }),
    );
    await this.cart.load();
  }

  async register(form: {
    name: string;
    email: string;
    password: string;
  }): Promise<void> {
    this.apply(
      await this.api.request("/register", { method: "POST", body: form }),
    );
    await this.cart.load();
  }

  async logout(): Promise<void> {
    this.apply(await this.api.request("/logout", { method: "POST", body: {} }));
    await this.cart.load();
  }
}
