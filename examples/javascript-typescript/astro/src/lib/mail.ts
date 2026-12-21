import type { Database } from "./db.ts";

// Local email backend: messages land in the outbox table instead of being sent.
export function sendMail(
  db: Database,
  recipient: string,
  subject: string,
  body: string,
  at: Date = new Date(),
): void {
  db.prepare(
    `
      INSERT INTO outbox (recipient, subject, body, created_at)
      VALUES (?, ?, ?, ?)
    `,
  ).run(recipient, subject, body, at.toISOString());
}

export function outbox(
  db: Database,
  recipient: string,
): { subject: string; body: string }[] {
  return db
    .prepare("SELECT subject, body FROM outbox WHERE recipient = ? ORDER BY id")
    .all(recipient)
    .map((row) => ({ ...row })) as never;
}
