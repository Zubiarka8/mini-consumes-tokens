export function requestLogger(req, res, next) {
  const { log } = req.app.locals;
  if (log)
    res.on("finish", () =>
      log(`${req.method} ${req.originalUrl} ${res.statusCode}`),
    );
  next();
}
