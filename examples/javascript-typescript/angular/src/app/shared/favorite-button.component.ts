import {
  Component,
  inject,
  input,
  linkedSignal,
  output,
  signal,
} from "@angular/core";
import { Router, RouterLink } from "@angular/router";
import { ApiService, type ApiError } from "../core/api.service";
import { SessionService } from "../core/session.service";

@Component({
  selector: "app-favorite-button",
  imports: [RouterLink],
  template: `
    @if (session.user()) {
      <button
        type="button"
        class="btn btn-outline-secondary"
        [attr.aria-pressed]="active()"
        (click)="toggle()"
      >
        {{ active() ? "★ Remove favorite" : "☆ Add to favorites" }}
      </button>
    } @else {
      <a
        class="btn btn-outline-secondary"
        routerLink="/login"
        [queryParams]="{ next: router.url }"
      >
        Log in to add favorites
      </a>
    }
    @if (error()) {
      <p
        class="text-danger small mb-0"
        role="alert"
      >
        {{ error() }}
      </p>
    }
  `,
})
export class FavoriteButtonComponent {
  protected readonly session = inject(SessionService);
  protected readonly router = inject(Router);
  private readonly api = inject(ApiService);

  readonly slug = input.required<string>();
  readonly favorite = input(false);
  readonly changed = output<boolean>();
  protected readonly active = linkedSignal(() => this.favorite());
  protected readonly error = signal("");

  async toggle(): Promise<void> {
    this.error.set("");
    const removing = this.active();
    try {
      await this.api.request(`/favorites/${this.slug()}`, {
        method: removing ? "DELETE" : "PUT",
        body: removing ? undefined : {},
      });
      this.active.set(!removing);
      this.changed.emit(!removing);
    } catch (failure) {
      this.error.set((failure as ApiError).message);
    }
  }
}
