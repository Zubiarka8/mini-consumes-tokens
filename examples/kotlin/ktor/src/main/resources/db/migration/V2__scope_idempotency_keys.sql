-- Idempotency keys are scoped to the customer: stored as '<userId>:<key>' so the global UNIQUE column enforces one order per customer and key.
UPDATE Orders SET IdempotencyKey = UserId || ':' || IdempotencyKey
