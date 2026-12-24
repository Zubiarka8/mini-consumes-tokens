import { HttpError, NotFoundError } from '../errors.js';

export function notFound(req, res, next) {
  next(new NotFoundError(`route ${req.method} ${req.path}`));
}

// Express recognises error handlers by their four parameters.
export function errorHandler(err, req, res, next) {
  if (res.headersSent) {
    next(err);
    return;
  }
  const status = err instanceof HttpError ? err.status : 500;
  res.status(status).json({ error: status === 500 ? 'internal error' : err.message, details: err.details });
}
