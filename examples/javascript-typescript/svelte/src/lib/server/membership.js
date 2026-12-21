import { transaction } from "./db.js";
import { NotFoundError, ValidationError } from "./errors.js";
import { defaultGateway, recordPayment } from "./payments.js";

/** @typedef {{ id: number, code: string, name: string, price_cents: number,
 * discount_percent: number, free_shipping: number }} Plan
 */

export function listPlans(db) {
  return db
    .prepare("SELECT * FROM plans ORDER BY price_cents")
    .all()
    .map((row) => ({ ...row }));
}

/** @returns {Plan | null} */
export function getMembership(db, userId) {
  if (!userId) return null;
  const row = db
    .prepare(
      "SELECT p.* FROM memberships m JOIN plans p ON p.id = m.plan_id WHERE m.user_id = ?",
    )
    .get(userId);
  return row ? { ...row } : null;
}

/** Joins a plan; the simulated charge runs last so a decline leaves no membership. */
export function joinPlan(
  db,
  userId,
  planCode,
  card,
  gateway = defaultGateway,
  at = new Date(),
) {
  const plan = db.prepare("SELECT * FROM plans WHERE code = ?").get(planCode);
  if (!plan) throw new NotFoundError("Plan not found.");
  return transaction(db, () => {
    if (getMembership(db, userId))
      throw new ValidationError("You are already a member.");
    db.prepare(
      "INSERT INTO memberships (user_id, plan_id, started_at) VALUES (?, ?, ?)",
    ).run(userId, plan.id, at.toISOString());
    const { reference } = gateway.charge(plan.price_cents, card);
    recordPayment(
      db,
      userId,
      "membership",
      plan.price_cents,
      reference,
      null,
      at,
    );
    return { ...plan };
  });
}
