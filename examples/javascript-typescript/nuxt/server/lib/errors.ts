export class StoreError extends Error {
  status: number;
  field: string;
  // Per-field messages for the form; a single-field error maps its field to its message.
  fields: Record<string, string>;

  constructor(
    message: string,
    status = 400,
    field = "",
    fields?: Record<string, string>,
  ) {
    super(message);
    this.name = new.target.name;
    this.status = status;
    this.field = field;
    this.fields = fields ?? (field ? { [field]: message } : {});
  }
}

// A rejected form: 400 with every failing field; the message is the first
// field's, so API callers see a reason.
export class ValidationError extends StoreError {
  constructor(fields: Record<string, string>) {
    const [field, message] = Object.entries(fields)[0];
    super(message, 400, field, fields);
  }
}

export function rejectInvalid(fields: Record<string, string>): void {
  if (Object.keys(fields).length) throw new ValidationError(fields);
}

export class NotFoundError extends StoreError {
  constructor(what = "Record") {
    super(`${what} not found`, 404);
  }
}

export class ForbiddenError extends StoreError {
  constructor(message = "You do not have access to this record") {
    super(message, 403);
  }
}

export class PaymentDeclined extends StoreError {
  constructor() {
    super("The card was declined; nothing was charged", 402, "card");
  }
}
