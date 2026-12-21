import { effect, inject, signal } from "@angular/core";
import { Router } from "@angular/router";
import type { ApiError, FieldErrors } from "./api.service";

/** Wraps a user action: busy flag, field errors and a success message for the template. */
export class Action<A extends unknown[] = []> {
  readonly busy = signal(false);
  readonly error = signal("");
  readonly fieldErrors = signal<FieldErrors>({});
  readonly message = signal("");

  constructor(private readonly action: (...args: A) => Promise<unknown>) {}

  async run(...args: A): Promise<void> {
    this.busy.set(true);
    this.error.set("");
    this.fieldErrors.set({});
    this.message.set("");
    try {
      const result = await this.action(...args);
      if (typeof result === "string") this.message.set(result);
    } catch (failure) {
      const { message, details } = failure as ApiError;
      this.error.set(message);
      this.fieldErrors.set(details ?? {});
      // Keyboard and screen reader users land on the first invalid field.
      if (Object.keys(details ?? {}).length) {
        setTimeout(() =>
          document.querySelector<HTMLElement>('[aria-invalid="true"]')?.focus(),
        );
      }
    } finally {
      this.busy.set(false);
    }
  }

  fieldError(name: string): string {
    return this.fieldErrors()[name] ?? "";
  }

  /** Editing a field drops its stale error, and the summary once no field error is left. */
  clearField(name: string): void {
    const { [name]: removed, ...rest } = this.fieldErrors();
    if (removed !== undefined) this.fieldErrors.set(rest);
    if (!Object.keys(rest).length) this.error.set("");
  }
}

/**
 * Loads data for a page and tracks loading/error state. Re-runs when a signal read by `loader`
 * changes. A 401 mid-session sends the visitor to the login page.
 */
export function loadResource<T>(loader: () => Promise<T>) {
  const router = inject(Router);
  const data = signal<T | null>(null);
  const error = signal<ApiError | null>(null);
  const loading = signal(false);

  async function reload(): Promise<void> {
    loading.set(true);
    error.set(null);
    try {
      data.set(await loader());
    } catch (failure) {
      if ((failure as ApiError).status === 401) {
        void router.navigate(["/login"], { queryParams: { next: router.url } });
      } else {
        error.set(failure as ApiError);
      }
    } finally {
      loading.set(false);
    }
  }

  effect(() => void reload());
  return { data, error, loading, reload };
}
