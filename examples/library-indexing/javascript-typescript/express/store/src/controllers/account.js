import {
  authenticate,
  createSession,
  deleteAddress,
  destroySession,
  listAddresses,
  mergeGuestCart,
  ownedAddress,
  registerUser,
  saveAddress,
  updateProfile,
} from "../domain/services.js";
import { AppError } from "../domain/errors.js";
import {
  setLongCookie,
  redirectWith,
  renderFailure,
  safeNext,
} from "../web/http.js";

// Starts the session and moves the guest cart into the account cart.
function signIn(req, res, user) {
  const db = req.app.locals.db;
  mergeGuestCart(db, user, req.cookies.cart);
  setLongCookie(res, "sid", createSession(db, user.id), 14);
  res.clearCookie("cart", { path: "/" });
}

export function showLogin(req, res) {
  res.render("account/login", { next: safeNext(req.query.next), values: {} });
}

export function login(req, res) {
  const next = safeNext(req.body.next);
  const values = { email: String(req.body.email ?? "") };
  try {
    const user = authenticate(
      req.app.locals.db,
      values.email,
      String(req.body.password ?? ""),
    );
    signIn(req, res, user);
    redirectWith(res, next);
  } catch (failure) {
    if (!(failure instanceof AppError)) throw failure;
    renderFailure(res, "account/login", failure, { next, values });
  }
}

export function showRegister(req, res) {
  res.render("account/register", {
    next: safeNext(req.query.next, "/account"),
    values: {},
  });
}

export function register(req, res) {
  const next = safeNext(req.body.next, "/account");
  const values = {
    name: String(req.body.name ?? ""),
    email: String(req.body.email ?? ""),
  };
  try {
    const user = registerUser(req.app.locals.db, {
      ...values,
      password: String(req.body.password ?? ""),
    });
    signIn(req, res, user);
    redirectWith(res, next, `Welcome, ${user.name}.`);
  } catch (failure) {
    if (!(failure instanceof AppError)) throw failure;
    renderFailure(res, "account/register", failure, { next, values });
  }
}

export function logout(req, res) {
  destroySession(req.app.locals.db, req.cookies.sid);
  res.clearCookie("sid", { path: "/" });
  res.redirect(303, "/");
}

function accountPage(req, res, failure = null, locals = {}) {
  const page = {
    addresses: listAddresses(req.app.locals.db, req.user),
    values: {},
    formName: "",
    ...locals,
  };
  if (failure) return renderFailure(res, "account/index", failure, page);
  res.render("account/index", page);
}

export function showAccount(req, res) {
  accountPage(req, res);
}

export function saveProfile(req, res) {
  const values = { name: String(req.body.name ?? "") };
  try {
    updateProfile(req.app.locals.db, req.user, values);
    redirectWith(res, "/account", "Profile saved.");
  } catch (failure) {
    if (!(failure instanceof AppError)) throw failure;
    accountPage(req, res, failure, { values, formName: "profile" });
  }
}

export function addAddress(req, res) {
  const values = { ...req.body, is_default: req.body.is_default === "1" };
  try {
    saveAddress(req.app.locals.db, req.user, values);
    redirectWith(res, "/account", "Address saved.");
  } catch (failure) {
    if (!(failure instanceof AppError)) throw failure;
    accountPage(req, res, failure, { values, formName: "address" });
  }
}

export function makeDefaultAddress(req, res) {
  const db = req.app.locals.db;
  const id = Number(req.params.id);
  const address = ownedAddress(db, req.user, id);
  saveAddress(db, req.user, { ...address, is_default: true }, id);
  redirectWith(res, "/account", "Default address updated.");
}

export function removeAddress(req, res) {
  deleteAddress(req.app.locals.db, req.user, Number(req.params.id));
  redirectWith(res, "/account", "Address removed.");
}
