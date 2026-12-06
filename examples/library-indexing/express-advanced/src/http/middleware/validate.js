import { ValidationError } from '../errors.js';

// Minimal schema: { field: 'string' | 'number' }. Real apps use a schema library.
export function validateBody(schema) {
  return function validate(req, res, next) {
    const problems = Object.entries(schema)
      .filter(([field, type]) => typeof req.body?.[field] !== type)
      .map(([field, type]) => `${field} must be a ${type}`);
    if (problems.length > 0) {
      next(new ValidationError(problems));
      return;
    }
    next();
  };
}
