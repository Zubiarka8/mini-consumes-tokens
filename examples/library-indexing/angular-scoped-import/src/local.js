import { signal } from "./core.js";

export function viaLocal(value) {
  return signal(value);
}
