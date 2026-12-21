import { Component, inject, signal } from "@angular/core";
import {
  NavigationEnd,
  Router,
  RouterLink,
  RouterLinkActive,
} from "@angular/router";
import { CartService } from "../core/cart.service";
import { SessionService } from "../core/session.service";

@Component({
  selector: "app-header",
  imports: [RouterLink, RouterLinkActive],
  templateUrl: "./header.component.html",
})
export class HeaderComponent {
  protected readonly session = inject(SessionService);
  protected readonly cart = inject(CartService);
  private readonly router = inject(Router);

  // Bootstrap's collapse markup driven by a signal, so the Bootstrap JS bundle is not needed.
  protected readonly menuOpen = signal(false);

  constructor() {
    this.router.events.subscribe((event) => {
      if (event instanceof NavigationEnd) this.menuOpen.set(false);
    });
    void this.session.load();
  }

  async logout(): Promise<void> {
    await this.session.logout();
    await this.router.navigate(["/"]);
  }
}
