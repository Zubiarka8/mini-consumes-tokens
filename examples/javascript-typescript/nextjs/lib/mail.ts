import { all, run, type Db } from "./db.ts";

export interface Mail {
  id: number;
  to_email: string;
  subject: string;
  body: string;
  created_at: string;
}

// Local mail backend: messages land in the outbox table instead of leaving the machine.
export function sendMail(
  db: Db,
  to: string,
  subject: string,
  body: string,
): void {
  run(
    db,
    "INSERT INTO outbox (to_email, subject, body, created_at) VALUES (?, ?, ?, ?)",
    to,
    subject,
    body,
    new Date().toISOString(),
  );
}

export function outbox(db: Db): Mail[] {
  return all<Mail>(db, "SELECT * FROM outbox ORDER BY id");
}
