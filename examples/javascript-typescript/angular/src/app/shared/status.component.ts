import { Component, input } from "@angular/core";
import { ApiError } from "../core/api.service";

/** Loading, error and empty states for a page section. */
@Component({
  selector: "app-status",
  template: `
    @if (loading()) {
      <p role="status">Loading…</p>
    } @else if (error()) {
      <p
        class="alert alert-danger"
        role="alert"
      >
        {{ message() }}
      </p>
    } @else if (empty()) {
      <p class="text-body-secondary">{{ empty() }}</p>
    }
  `,
})
export class StatusComponent {
  readonly error = input<ApiError | string | null>(null);
  readonly loading = input(false);
  readonly empty = input("");

  message(): string {
    const error = this.error();
    return typeof error === "string" ? error : (error?.message ?? "");
  }
}
