import { PermissionDenied } from "../domain/errors.js";

// Anonymous visitors go to the login page and come back afterwards.
export function requireLogin(req, res, next) {
  if (req.user) return next();
  res.redirect(
    303,
    `/account/login?next=${encodeURIComponent(req.originalUrl)}`,
  );
}

export function requireRole(...roles) {
  return function roleMiddleware(req, res, next) {
    if (!roles.includes(req.user?.role)) throw new PermissionDenied();
    next();
  };
}
