import { nowIso } from "./db.js";

// Local mail backend: messages land in the mail_outbox table instead of leaving the machine.
export function sendMail(db, to, subject, body) {
  db.prepare(
    `
      INSERT INTO mail_outbox (to_email, subject, body, created_at)
      VALUES (?, ?, ?, ?)
    `,
  ).run(to, subject, body, nowIso());
}

export function outbox(db) {
  return db
    .prepare("SELECT to_email, subject, body FROM mail_outbox ORDER BY id")
    .all();
}
