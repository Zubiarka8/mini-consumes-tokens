// Domain failures carry a message that is safe to show on the page.
export class StoreError extends Error {
  readonly status: number = 400;
}
export class ValidationError extends StoreError {}
export class NotFoundError extends StoreError {
  override readonly status = 404;
}
export class ForbiddenError extends StoreError {
  override readonly status = 403;
}
export class PaymentDeclinedError extends StoreError {
  override readonly status = 402;
}
