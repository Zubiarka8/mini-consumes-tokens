// Every expected failure is an AppError; the HTTP layer maps `status` onto the response.
export class AppError extends Error {
  constructor(message, status = 400, details = undefined) {
    super(message);
    this.name = this.constructor.name;
    this.status = status;
    this.details = details;
  }
}

export class ValidationError extends AppError {
  constructor(message, details) {
    super(message, 400, details);
  }
}

export class AuthRequired extends AppError {
  constructor(message = "Please log in to continue.") {
    super(message, 401);
  }
}

export class PermissionDenied extends AppError {
  constructor(message = "You do not have permission to do that.") {
    super(message, 403);
  }
}

export class NotFound extends AppError {
  constructor(message = "Not found.", details = undefined) {
    super(message, 404, details);
  }
}

export class Conflict extends AppError {
  constructor(message, details = undefined) {
    super(message, 409, details);
  }
}

export class PaymentDeclined extends AppError {
  constructor(
    message = "The card was declined.",
    details = { card_number: "This card was declined. Use a different card." },
  ) {
    super(message, 402, details);
  }
}
