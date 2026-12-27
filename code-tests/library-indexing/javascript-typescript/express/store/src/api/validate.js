import { AppError, ValidationError } from "../domain/errors.js";

// Minimal schema: { field: "string" | "number" }. JSON only, so a cross-site form cannot post.
export function validateBody(schema) {
  return function validate(req, res, next) {
    if (!req.is("application/json"))
      throw new AppError("Send the body as application/json.", 415);
    const errors = Object.fromEntries(
      Object.entries(schema)
        .filter(([field, type]) => typeof req.body?.[field] !== type)
        .map(([field, type]) => [field, `Must be a ${type}.`]),
    );
    if (Object.keys(errors).length)
      throw new ValidationError("Please fix the highlighted fields.", errors);
    next();
  };
}
