// Domain failures carry the HTTP status the routes should answer with.
export class DomainError extends Error {
  constructor(message, status = 400) {
    super(message);
    this.name = new.target.name;
    this.status = status;
  }
}

export class ValidationError extends DomainError {
  /** @param {Record<string, string>} fields per-field messages for forms */
  constructor(message, fields = {}) {
    super(message, 400);
    this.fields = fields;
  }
}

export class CouponError extends ValidationError {}

export class PaymentDeclinedError extends DomainError {
  constructor(message = "The card was declined. No money was taken.") {
    super(message, 402);
  }
}

export class AuthorizationError extends DomainError {
  constructor(message = "You do not have access to this record.") {
    super(message, 403);
  }
}

export class NotFoundError extends DomainError {
  constructor(message = "Not found.") {
    super(message, 404);
  }
}
