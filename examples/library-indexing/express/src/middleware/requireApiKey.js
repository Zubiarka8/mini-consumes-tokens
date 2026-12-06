export function requireApiKey(req, res, next) {
  if (req.get('x-api-key') !== process.env.CATALOG_API_KEY) {
    return res.status(401).json({ error: 'missing or invalid API key' });
  }
  next();
}
