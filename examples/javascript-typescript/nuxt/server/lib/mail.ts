import type { Db } from "./db.ts";
import { isoNow } from "./db.ts";

// Local mail backend: messages land in the outbox table instead of being sent.
export function sendEmail(
  db: Db,
  recipient: string,
  subject: string,
  body: string,
  now = new Date(),
): number {
  const result = db
    .prepare(
      "INSERT INTO outbox_emails (recipient, subject, body, created_at) VALUES (?, ?, ?, ?)",
    )
    .run(recipient, subject, body, isoNow(now));
  return Number(result.lastInsertRowid);
}

export function listOutbox(
  db: Db,
  recipient: string,
): { subject: string; body: string }[] {
  return db
    .prepare(
      "SELECT subject, body FROM outbox_emails WHERE recipient = ? ORDER BY id",
    )
    .all(recipient) as { subject: string; body: string }[];
}
