import * as store from "./services.js";
import { AppError } from "./errors.js";

const MAX_BODY_BYTES = 64 * 1024;
const COOKIE_BASE = "HttpOnly; SameSite=Lax; Path=/";

function parseCookies(header = "") {
  return Object.fromEntries(
    header
      .split(";")
      .map((part) => part.trim().split("="))
      .filter(([key]) => key)
      .map(([key, ...rest]) => [key, decodeURIComponent(rest.join("="))]),
  );
}

async function readJson(req) {
  if (req.method === "GET") return {};
  // Requiring JSON blocks cross-site form posts; SameSite=Lax cookies cover the rest.
  if (!String(req.headers["content-type"] ?? "").startsWith("application/json"))
    throw new AppError("Send JSON.", 415);
  let size = 0;
  const chunks = [];
  for await (const chunk of req) {
    size += chunk.length;
    if (size > MAX_BODY_BYTES)
      throw new AppError("Request body too large.", 413);
    chunks.push(chunk);
  }
  try {
    return chunks.length
      ? JSON.parse(Buffer.concat(chunks).toString("utf8"))
      : {};
  } catch {
    throw new AppError("Malformed JSON.", 400);
  }
}

/**
 * Builds the JSON API as a plain (req, res, next) handler so it can sit in front of Vite or
 * static files.
 */
export function createApi(db) {
  const routes = [];
  const route = (method, path, handler) =>
    routes.push({
      method,
      pattern: new RegExp(`^${path.replace(/:(\w+)/g, "(?<$1>[^/]+)")}$`),
      handler,
    });

  route("GET", "/api/session", ({ user }) => ({
    user,
    membership: store.activeMembership(db, user),
  }));
  route("POST", "/api/register", ({ body, ctx }) => {
    const user = store.registerUser(db, body);
    return ctx.login(user);
  });
  route("POST", "/api/login", ({ body, ctx }) =>
    ctx.login(store.authenticate(db, body.email, body.password)),
  );
  route("POST", "/api/logout", ({ ctx }) => ctx.logout());
  route("PUT", "/api/profile", ({ user, body }) => ({
    user: store.updateProfile(db, user, body),
  }));
  route("GET", "/api/addresses", ({ user }) => store.listAddresses(db, user));
  route("POST", "/api/addresses", ({ user, body }) =>
    store.saveAddress(db, user, body),
  );
  route("PUT", "/api/addresses/:id", ({ user, body, params }) =>
    store.saveAddress(db, user, body, Number(params.id)),
  );
  route(
    "DELETE",
    "/api/addresses/:id",
    ({ user, params }) =>
      store.deleteAddress(db, user, Number(params.id)) ?? { ok: true },
  );

  route("GET", "/api/categories", () => store.listCategories(db));
  route("GET", "/api/products", ({ user, query }) =>
    store.listProducts(
      db,
      {
        q: query.get("q") ?? "",
        category: query.get("category") ?? "",
        inStock: query.get("in_stock") === "1",
        sort: query.get("sort") ?? "name",
        page: query.get("page") ?? 1,
      },
      user,
    ),
  );
  route("GET", "/api/products/:slug", ({ user, params }) =>
    store.getProduct(db, params.slug, user),
  );
  route("GET", "/api/favorites", ({ user }) => store.listFavorites(db, user));
  route("PUT", "/api/favorites/:slug", ({ user, params }) =>
    store.setFavorite(db, user, params.slug, true),
  );
  route("DELETE", "/api/favorites/:slug", ({ user, params }) =>
    store.setFavorite(db, user, params.slug, false),
  );

  route("GET", "/api/cart", ({ ctx, query }) =>
    store.cartSummary(db, ctx.owner(), query.get("coupon") ?? ""),
  );
  route("POST", "/api/cart", ({ ctx, body }) => {
    const { cart, message } = store.addToCart(
      db,
      ctx.owner(),
      body.slug,
      "quantity" in body ? body.quantity : 1,
    );
    if (cart.guest_token) ctx.setGuestToken(cart.guest_token);
    return { message };
  });
  route(
    "PUT",
    "/api/cart/:slug",
    ({ ctx, body, params }) =>
      store.updateCartLine(db, ctx.owner(), params.slug, body.quantity) ?? {
        ok: true,
      },
  );
  route(
    "DELETE",
    "/api/cart/:slug",
    ({ ctx, params }) =>
      store.removeCartLine(db, ctx.owner(), params.slug) ?? { ok: true },
  );
  route(
    "DELETE",
    "/api/cart",
    ({ ctx }) => store.emptyCart(db, ctx.owner()) ?? { ok: true },
  );

  route("GET", "/api/plans", () => store.listPlans(db));
  route("POST", "/api/membership", ({ user, body }) =>
    store.joinPlan(db, user, body.plan, body.card_number),
  );
  route("POST", "/api/checkout", ({ user, body, res }) => {
    const { order, created } = store.placeOrder(db, user, {
      addressId: Number(body.address_id),
      cardNumber: body.card_number,
      couponCode: body.coupon ?? "",
      idempotencyKey: body.idempotency_key,
    });
    res.statusCode = created ? 201 : 200;
    return order;
  });
  route("GET", "/api/orders", ({ user, query }) =>
    store.listOrders(db, user, {
      status: query.get("status") ?? "",
      q: query.get("q") ?? "",
    }),
  );
  route("GET", "/api/orders/:id", ({ user, params }) =>
    store.getOrder(db, user, Number(params.id)),
  );
  route("POST", "/api/orders/:id/cancel", ({ user, params }) =>
    store.cancelOrder(db, user, Number(params.id)),
  );
  route("POST", "/api/orders/:id/returns", ({ user, params, body }) =>
    store.requestReturn(db, user, Number(params.id), body),
  );
  route("POST", "/api/orders/:id/shipment", ({ user, params, body }) =>
    store.advanceShipment(
      db,
      user,
      Number(params.id),
      body.status,
      body.note ?? "",
    ),
  );

  route("GET", "/api/admin/returns", ({ user, query }) =>
    store.listReturns(db, user, query.get("status") ?? "requested"),
  );
  route("POST", "/api/admin/returns/:id", ({ user, params, body }) => {
    // A typo must not fall through to "reject": only the two named decisions change a return.
    if (!["approve", "reject"].includes(body.decision))
      throw new AppError("Choose approve or reject.", 400);
    return store.decideReturn(
      db,
      user,
      Number(params.id),
      body.decision === "approve",
    );
  });
  route("POST", "/api/admin/products/:slug/restock", ({ user, params, body }) =>
    store.restock(db, user, params.slug, body.quantity),
  );
  route("GET", "/api/admin/coupons", ({ user }) => store.listCoupons(db, user));

  return async function handleApi(req, res, next) {
    const url = new URL(req.url, "http://localhost");
    if (!url.pathname.startsWith("/api/")) return next();
    const cookies = parseCookies(req.headers.cookie);
    const headers = [];
    const user = store.userForSession(db, cookies.sid);
    const ctx = {
      owner: () => ({ user, guestToken: cookies.cart }),
      setGuestToken: (token) =>
        headers.push(`cart=${token}; ${COOKIE_BASE}; Max-Age=2592000`),
      login: (account) => {
        store.mergeGuestCart(db, account, cookies.cart);
        headers.push(
          `sid=${store.createSession(db, account.id)}; ${COOKIE_BASE}; Max-Age=1209600`,
          `cart=; ${COOKIE_BASE}; Max-Age=0`,
        );
        return {
          user: account,
          membership: store.activeMembership(db, account),
        };
      },
      logout: () => {
        store.destroySession(db, cookies.sid);
        headers.push(`sid=; ${COOKIE_BASE}; Max-Age=0`);
        return { user: null };
      },
    };
    try {
      const match = routes
        .map((entry) => ({ entry, found: entry.pattern.exec(url.pathname) }))
        .find(({ entry, found }) => found && entry.method === req.method);
      if (!match) throw new AppError("Not found.", 404);
      const body = await readJson(req);
      const result = match.entry.handler({
        user,
        body,
        ctx,
        res,
        query: url.searchParams,
        params: match.found.groups ?? {},
      });
      send(
        res,
        res.statusCode === 201 ? 201 : 200,
        result ?? { ok: true },
        headers,
      );
    } catch (error) {
      if (error instanceof AppError)
        return send(
          res,
          error.status,
          { error: error.message, details: error.details },
          headers,
        );
      if (/constraint failed/i.test(error.message ?? ""))
        return send(
          res,
          409,
          { error: "That change conflicts with existing data." },
          headers,
        );
      console.error(error);
      send(
        res,
        500,
        { error: "Something went wrong on our side. Please try again." },
        headers,
      );
    }
  };
}

function send(res, status, payload, cookies) {
  if (cookies.length) res.setHeader("Set-Cookie", cookies);
  res.writeHead(status, {
    "Content-Type": "application/json; charset=utf-8",
    "Cache-Control": "no-store",
  });
  res.end(JSON.stringify(payload));
}
