export class HttpError extends Error {
  constructor(status, message, details) {
    super(message);
    this.status = status;
    this.details = details;
  }
}

export class NotFoundError extends HttpError {
  constructor(what) {
    super(404, `${what} not found`);
  }
}

export class ValidationError extends HttpError {
  constructor(details) {
    super(422, 'invalid request body', details);
  }
}
