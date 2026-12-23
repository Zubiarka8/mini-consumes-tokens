import { signal } from "@angular/core";

export function viaScoped(value) {
  return signal(value);
}
