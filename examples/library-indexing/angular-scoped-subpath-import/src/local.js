import { toSignal } from "./rxjs-interop.js";

export function viaLocal(value) {
  return toSignal(value);
}
