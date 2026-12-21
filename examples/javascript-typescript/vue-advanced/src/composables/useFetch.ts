import { ref, toValue, watchEffect, type MaybeRefOrGetter, type Ref } from 'vue';

export function useFetch<T>(url: MaybeRefOrGetter<string>) {
  const data = ref<T | null>(null) as Ref<T | null>;
  const error = ref<Error | null>(null);

  watchEffect(async (onCleanup) => {
    const controller = new AbortController();
    onCleanup(() => controller.abort());
    error.value = null;
    try {
      const response = await fetch(toValue(url), { signal: controller.signal });
      if (!response.ok) throw new Error(`HTTP ${response.status}`);
      data.value = (await response.json()) as T;
    } catch (err) {
      if (!controller.signal.aborted) error.value = err as Error;
    }
  });

  return { data, error };
}
