import { customRef } from 'vue';

export function useDebounced<T>(initial: T, delayMs = 250) {
  let timer: ReturnType<typeof setTimeout> | undefined;
  let value = initial;
  return customRef<T>((track, trigger) => ({
    get() {
      track();
      return value;
    },
    set(next) {
      clearTimeout(timer);
      timer = setTimeout(() => {
        value = next;
        trigger();
      }, delayMs);
    },
  }));
}
