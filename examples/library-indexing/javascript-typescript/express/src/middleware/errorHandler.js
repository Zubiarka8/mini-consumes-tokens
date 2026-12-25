export function notFound(req, res) {
  res.status(404).json({ error: `no route for ${req.method} ${req.path}` });
}

export function errorHandler(err, req, res, next) {
  if (res.headersSent) return next(err);
  res.status(500).json({ error: 'internal error' });
}
