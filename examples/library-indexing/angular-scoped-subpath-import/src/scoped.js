import { toSignal } from "@angular/core/rxjs-interop";

export function viaScoped(value) {
  return toSignal(value, { manualCleanup: true });
}
