/** Local mail backend: messages land in the outbox table instead of leaving the machine. */
export class Outbox {
  constructor(db) {
    this.db = db;
  }

  send(recipient, subject, body, at = new Date()) {
    this.db
      .prepare(
        "INSERT INTO outbox (recipient, subject, body, created_at) VALUES (?, ?, ?, ?)",
      )
      .run(recipient, subject, body, at.toISOString());
  }

  messagesFor(recipient) {
    return this.db
      .prepare(
        "SELECT subject, body FROM outbox WHERE recipient = ? ORDER BY id",
      )
      .all(recipient)
      .map((row) => ({ ...row }));
  }
}
