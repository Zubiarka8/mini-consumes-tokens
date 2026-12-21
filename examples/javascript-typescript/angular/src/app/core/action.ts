import { effect, inject, signal, type WritableSignal } from "@angular/core";
import { Router } from "@angular/router";
import type { ApiError, FieldErrors } from "./api.service";

/** Wraps a user action: busy flag, field errors and a success message for the template. */
export class Action<A extends unknown[] = []> {
  readonly busy = signal(false);
  readonly error = signal("");
  readonly fieldErrors = signal<FieldErrors>({});
  readonly message = signal("");

  private readonly action: (...args: A) => Promise<unknown>;

  private pending = 0;
  private readonly singleFlight: boolean;

  constructor(action: (...args: A) => Promise<unknown>, singleFlight = false) {
    this.action = action;
    this.singleFlight = singleFlight;
  }

  async run(...args: A): Promise<void> {
    // Some actions, such as restocking, must not repeat while pending.
    if (this.singleFlight && this.busy()) return;
    this.pending += 1;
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
      this.pending -= 1;
      this.busy.set(this.pending > 0);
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

export interface Loader<T> {
  data: WritableSignal<T | null>;
  error: WritableSignal<ApiError | null>;
  loading: WritableSignal<boolean>;
  reload: () => Promise<void>;
}

/**
 * Tracks loading/error state for `loader`. Only the latest reload may commit: a slower, older
 * response must not replace newer results. `onUnauthorized` handles a 401 mid-session.
 */
export function createLoader<T>(
  loader: () => Promise<T>,
  onUnauthorized: () => void,
): Loader<T> {
  const data = signal<T | null>(null);
  const error = signal<ApiError | null>(null);
  const loading = signal(false);
  let latest = 0;

  async function reload(): Promise<void> {
    const mine = ++latest;
    loading.set(true);
    error.set(null);
    try {
      const result = await loader();
      if (mine === latest) data.set(result);
    } catch (failure) {
      if (mine !== latest) return;
      if ((failure as ApiError).status === 401) onUnauthorized();
      else error.set(failure as ApiError);
    } finally {
      if (mine === latest) loading.set(false);
    }
  }

  return { data, error, loading, reload };
}

/**
 * Loads data for a page. Re-runs when a signal read by `loader` changes. A 401 mid-session
 * sends the visitor to the login page.
 */
export function loadResource<T>(loader: () => Promise<T>): Loader<T> {
  const router = inject(Router);
  const resource = createLoader(loader, () => {
    void router.navigate(["/login"], { queryParams: { next: router.url } });
  });
  effect(() => void resource.reload());
  return resource;
}
