import { activeMembership, joinPlan, listPlans } from "../domain/services.js";
import { AppError } from "../domain/errors.js";
import { cardNumberError } from "../shared/validation.js";
import { redirectWith, renderFailure } from "../web/http.js";

function membershipPage(req, res, failure = null, values = {}) {
  const db = req.app.locals.db;
  const page = {
    plans: listPlans(db),
    current: activeMembership(db, req.user),
    values,
  };
  if (failure) return renderFailure(res, "membership", failure, page);
  res.render("membership", page);
}

export function showMembership(req, res) {
  membershipPage(req, res);
}

export function join(req, res) {
  const values = { plan: String(req.body.plan ?? "") };
  try {
    const card = cardNumberError(req.body.card_number);
    if (card)
      throw new AppError("Please fix the highlighted fields.", 400, {
        card_number: card,
      });
    joinPlan(req.app.locals.db, req.user, values.plan, req.body.card_number);
    redirectWith(res, "/membership", "Welcome to the plan.");
  } catch (failure) {
    if (!(failure instanceof AppError)) throw failure;
    membershipPage(req, res, failure, values);
  }
}
