// Client-side toast state. Only enhance callbacks (browser) write it, so SSR
// never shares it between requests.
export const feedback = $state({ message: "", tone: "info" });

let timer;

export function notify(message, tone = "info") {
  feedback.message = message;
  feedback.tone = tone;
  clearTimeout(timer);
  timer = setTimeout(() => (feedback.message = ""), 5000);
}

/** A `use:enhance` submit function that shows the action's message and keeps form values. */
export function withFeedback() {
  return async ({ result, update }) => {
    if (result.type === "success" && result.data?.message)
      notify(result.data.message);
    if (result.type === "failure")
      notify(result.data?.message ?? "Something went wrong.", "error");
    await update({ reset: false });
  };
}
