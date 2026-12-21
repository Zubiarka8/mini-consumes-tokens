import { ValidationError } from "./errors.ts";

export function text(
  form: FormData,
  name: string,
  required: boolean = true,
): string {
  const value = form.get(name);
  const trimmed = typeof value === "string" ? value.trim() : "";
  if (required && !trimmed)
    throw new ValidationError(
      `The ${name.replace(/_/g, " ")} field is required.`,
    );
  return trimmed;
}

export function integer(
  form: FormData,
  name: string,
  fallback: number | null = null,
): number {
  const raw = form.get(name);
  const value =
    typeof raw === "string" && raw.trim() !== "" ? Number(raw) : fallback;
  if (value === null || !Number.isInteger(value))
    throw new ValidationError(
      `The ${name.replace(/_/g, " ")} field must be a whole number.`,
    );
  return value;
}

// Only same-site relative paths are followed after login or a form post.
export function safeNext(value: string | null, fallback: string = "/"): string {
  return value && value.startsWith("/") && !value.startsWith("//")
    ? value
    : fallback;
}
