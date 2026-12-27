import { AppError } from "../domain/errors.js";

export function notFound(req, res) {
  res.status(404).render("404", { error: "" });
}

// Expected failures become 4xx pages; anything else is logged and shown as a generic 500.
export function errorHandler(failure, req, res, next) {
  if (res.headersSent) return next(failure);
  if (failure.details?.cookie)
    res.clearCookie(failure.details.cookie, { path: "/" });
  if (failure instanceof AppError) {
    if (failure.status === 401)
      return res.redirect(
        303,
        `/account/login?next=${encodeURIComponent(req.originalUrl)}`,
      );
    if (failure.status === 403) return res.status(403).render("403", {});
    if (failure.status === 404) return res.status(404).render("404", {});
    return res.status(failure.status).render("error", {
      status: failure.status,
      error: failure.message,
    });
  }
  // Express and its body parser mark bad input, such as a malformed URL, with a 4xx status.
  if (failure.status >= 400 && failure.status < 500)
    return res.status(failure.status).render("error", {
      status: failure.status,
      error: "That request could not be understood.",
    });
  if (/constraint failed/i.test(failure.message ?? ""))
    return res.status(409).render("error", {
      status: 409,
      error: "That change conflicts with existing data.",
    });
  console.error(failure);
  res.status(500).render("error", {
    status: 500,
    error: "Something went wrong on our side. Please try again.",
  });
}
