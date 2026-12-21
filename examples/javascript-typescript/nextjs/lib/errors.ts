// Every expected business rejection is a StoreError, so actions can show its message.
export class StoreError extends Error {
  constructor(message: string) {
    super(message);
    this.name = new.target.name;
  }
}
export class ValidationError extends StoreError {}
export class AuthError extends StoreError {}
export class StockError extends StoreError {}
export class CouponError extends StoreError {}
export class PaymentDeclined extends StoreError {}
export class TransitionError extends StoreError {}
