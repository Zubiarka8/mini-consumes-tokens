import { AppError, NotFound } from "../domain/errors.js";

export function apiNotFound(req, res, next) {
  next(new NotFound(`No API route for ${req.method} ${req.path}.`));
}

// Express recognises error handlers by their four parameters.
export function apiErrorHandler(failure, req, res, next) {
  if (res.headersSent) return next(failure);
  const known = failure instanceof AppError;
  const status = known || failure.status < 500 ? failure.status : 500;
  if (!status || status === 500) {
    console.error(failure);
    return res.status(500).json({ error: "internal error" });
  }
  res.status(status).json({
    error: known ? failure.message : "That request could not be understood.",
    details: failure.details,
  });
}
