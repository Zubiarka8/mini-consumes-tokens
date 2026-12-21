import { nextTick, ref, watch } from "vue";
import { useRouter } from "vue-router";

/**
 * Loads data for a view and tracks loading/error state. Re-runs when `source` changes.
 * A 401 mid-session (expired cookie) sends the visitor to the login page.
 */
export function useResource(loader, source = null) {
  const router = useRouter();
  const data = ref(null);
  const error = ref(null);
  const loading = ref(false);

  async function reload() {
    loading.value = true;
    error.value = null;
    try {
      data.value = await loader();
    } catch (failure) {
      if (failure.status === 401)
        return router.push({
          name: "login",
          query: { next: router.currentRoute.value.fullPath },
        });
      error.value = failure;
    } finally {
      loading.value = false;
    }
  }

  if (source) watch(source, reload, { immediate: true, deep: true });
  else reload();
  return { data, error, loading, reload };
}

/** Wraps a user action: busy flag, field errors and a success message for the template. */
export function useAction(action) {
  const busy = ref(false);
  const error = ref("");
  const fieldErrors = ref({});
  const message = ref("");

  async function run(...args) {
    busy.value = true;
    error.value = "";
    fieldErrors.value = {};
    message.value = "";
    try {
      const result = await action(...args);
      if (typeof result === "string") message.value = result;
      return result;
    } catch (failure) {
      error.value = failure.message;
      fieldErrors.value = failure.details ?? {};
      // Move focus to the first field marked invalid so keyboard and screen reader users land
      // on it.
      if (Object.keys(fieldErrors.value).length)
        nextTick(() =>
          document.querySelector('[aria-invalid="true"]')?.focus(),
        );
      return undefined;
    } finally {
      busy.value = false;
    }
  }

  /**
   * Called when the user edits a field: drops its stale error, and the summary once no field
   * error is left.
   */
  function clearField(name) {
    if (!(name in fieldErrors.value)) {
      if (!Object.keys(fieldErrors.value).length) error.value = "";
      return;
    }
    const { [name]: _removed, ...rest } = fieldErrors.value;
    fieldErrors.value = rest;
    if (!Object.keys(rest).length) error.value = "";
  }

  return { busy, error, fieldErrors, message, run, clearField };
}
