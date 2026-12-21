// Field-local errors for one form: inputs bind field(name) (their id is the
// field name), FieldError shows the message,
// and a role="alert" summary announces the failure. Editing a field clears its
// message; the summary goes with the last one.
export function useFormErrors() {
  const errors = reactive<Record<string, string>>({});
  const summary = ref("");

  function reset() {
    for (const name of Object.keys(errors)) delete errors[name];
    summary.value = "";
  }

  function show(fields: Record<string, string>, message = "") {
    reset();
    Object.assign(errors, fields);
    const count = Object.keys(fields).length;
    summary.value =
      message ||
      (count === 1
        ? "Fix the highlighted field."
        : `Fix the ${count} highlighted fields.`);
    const first = Object.keys(fields)[0];
    if (first && import.meta.client)
      nextTick(() => document.getElementById(first)?.focus());
  }

  // Browser-side check with the shared rules; true when the form may be sent.
  function check(fields: Record<string, string>): boolean {
    if (Object.keys(fields).length) show(fields);
    else reset();
    return !Object.keys(fields).length;
  }

  // Server rejection: its field messages when it has any, otherwise its message
  // (or a fallback) in the summary only.
  function fail(error: unknown, rename: Record<string, string> = {}) {
    const fields = Object.fromEntries(
      Object.entries(errorFields(error)).map(([name, message]) => [
        rename[name] ?? name,
        message,
      ]),
    );
    show(fields, Object.keys(fields).length ? "" : errorMessage(error));
  }

  function clear(name: string) {
    delete errors[name];
    if (!Object.keys(errors).length) summary.value = "";
  }

  function field(name: string, hint = "") {
    return {
      id: name,
      class: { "is-invalid": Boolean(errors[name]) },
      "aria-invalid": errors[name] ? "true" : "false",
      "aria-describedby":
        [hint, errors[name] && `${name}-error`].filter(Boolean).join(" ") ||
        undefined,
      onInput: () => clear(name),
    };
  }

  return { errors, summary, reset, show, check, fail, clear, field };
}
