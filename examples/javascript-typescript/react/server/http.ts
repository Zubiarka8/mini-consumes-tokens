import {
  createServer,
  type IncomingMessage,
  type Server,
  type ServerResponse,
} from "node:http";
import { readFile } from "node:fs/promises";
import { extname, join, normalize } from "node:path";
import * as store from "./services.ts";
import type { Database } from "./db.ts";

type Context = {
  db: Database;
  user: store.User | null;
  body: any;
  query: URLSearchParams;
  params: string[];
  cookies: Record<string, string>;
  setCookie: (name: string, value: string, maxAge?: number) => void;
};
type Handler = (ctx: Context) => unknown;

const MAX_BODY_BYTES = 64 * 1024;
const TYPES: Record<string, string> = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript",
  ".css": "text/css",
  ".svg": "image/svg+xml",
  ".jpg": "image/jpeg",
  ".md": "text/markdown; charset=utf-8",
};

const staff = (ctx: Context) =>
  store.requireUser(ctx.user, "support", "manager");
const manager = (ctx: Context) => store.requireUser(ctx.user, "manager");
const customer = (ctx: Context) => store.requireUser(ctx.user);
const owner = (ctx: Context): store.CartOwner => ({
  user: ctx.user,
  token: ctx.cookies.cart,
});

function login(ctx: Context, user: store.User) {
  store.mergeGuestCart(ctx.db, ctx.cookies.cart, user);
  ctx.setCookie("cart", "", 0);
  ctx.setCookie("session", store.startSession(ctx.db, user));
  return session(ctx, user);
}

function session(ctx: Context, user = ctx.user) {
  return {
    user,
    membership: store.activeMembership(ctx.db, user),
    cartCount: store.viewCart(ctx.db, { ...owner(ctx), user }).count,
  };
}

function guestCart(
  ctx: Context,
  result: ReturnType<typeof store.setQuantity>,
  cartOwner: store.CartOwner,
) {
  if (!ctx.user && cartOwner.token !== ctx.cookies.cart)
    ctx.setCookie("cart", cartOwner.token as string);
  return result;
}

export const ROUTES: [string, RegExp, Handler][] = [
  ["GET", /^\/api\/session$/, (ctx) => session(ctx)],
  [
    "POST",
    /^\/api\/register$/,
    (ctx) =>
      login(
        ctx,
        store.createUser(
          ctx.db,
          String(ctx.body.email ?? ""),
          String(ctx.body.name ?? ""),
          String(ctx.body.password ?? ""),
        ),
      ),
  ],
  [
    "POST",
    /^\/api\/login$/,
    (ctx) =>
      login(ctx, store.authenticate(ctx.db, ctx.body.email, ctx.body.password)),
  ],
  [
    "POST",
    /^\/api\/logout$/,
    (ctx) => {
      store.endSession(ctx.db, ctx.cookies.session ?? "");
      ctx.setCookie("session", "", 0);
      return { user: null };
    },
  ],
  ["GET", /^\/api\/categories$/, (ctx) => store.listCategories(ctx.db)],
  [
    "GET",
    /^\/api\/products$/,
    (ctx) =>
      store.searchProducts(
        ctx.db,
        {
          q: ctx.query.get("q") ?? "",
          category: ctx.query.get("category") ?? "",
          inStock: ctx.query.get("inStock") === "1",
          sort: ctx.query.get("sort") ?? "name",
          page: Number(ctx.query.get("page") ?? 1),
        },
        ctx.user,
      ),
  ],
  [
    "GET",
    /^\/api\/products\/([\w-]+)$/,
    (ctx) => store.getProduct(ctx.db, ctx.params[0], ctx.user),
  ],
  [
    "PUT",
    /^\/api\/favorites\/([\w-]+)$/,
    (ctx) => ({
      favorite: store.setFavorite(ctx.db, customer(ctx), ctx.params[0], true),
    }),
  ],
  [
    "DELETE",
    /^\/api\/favorites\/([\w-]+)$/,
    (ctx) => ({
      favorite: store.setFavorite(ctx.db, customer(ctx), ctx.params[0], false),
    }),
  ],
  [
    "GET",
    /^\/api\/favorites$/,
    (ctx) => store.listFavorites(ctx.db, customer(ctx)),
  ],
  [
    "GET",
    /^\/api\/cart$/,
    (ctx) => store.viewCart(ctx.db, owner(ctx), ctx.query.get("coupon") ?? ""),
  ],
  [
    "POST",
    /^\/api\/cart\/([\w-]+)$/,
    (ctx) => {
      const o = owner(ctx);
      return guestCart(
        ctx,
        store.setQuantity(
          ctx.db,
          o,
          ctx.params[0],
          Number(ctx.body.quantity ?? 1),
          true,
        ),
        o,
      );
    },
  ],
  [
    "PUT",
    /^\/api\/cart\/([\w-]+)$/,
    (ctx) => {
      const o = owner(ctx);
      return guestCart(
        ctx,
        store.setQuantity(ctx.db, o, ctx.params[0], Number(ctx.body.quantity)),
        o,
      );
    },
  ],
  [
    "DELETE",
    /^\/api\/cart$/,
    (ctx) => {
      store.emptyCart(ctx.db, owner(ctx));
      return store.viewCart(ctx.db, owner(ctx));
    },
  ],
  ["GET", /^\/api\/plans$/, (ctx) => store.listPlans(ctx.db)],
  [
    "POST",
    /^\/api\/membership$/,
    (ctx) =>
      store.joinPlan(
        ctx.db,
        customer(ctx),
        String(ctx.body.plan ?? ""),
        String(ctx.body.cardNumber ?? ""),
      ),
  ],
  [
    "GET",
    /^\/api\/addresses$/,
    (ctx) => store.listAddresses(ctx.db, customer(ctx)),
  ],
  [
    "POST",
    /^\/api\/addresses$/,
    (ctx) => store.saveAddress(ctx.db, customer(ctx), ctx.body),
  ],
  [
    "PUT",
    /^\/api\/addresses\/(\d+)\/default$/,
    (ctx) =>
      store.setDefaultAddress(ctx.db, customer(ctx), Number(ctx.params[0])),
  ],
  [
    "POST",
    /^\/api\/checkout$/,
    (ctx) => store.placeOrder(ctx.db, customer(ctx), ctx.body),
  ],
  [
    "GET",
    /^\/api\/orders$/,
    (ctx) =>
      store.listOrders(ctx.db, customer(ctx), {
        q: ctx.query.get("q") ?? "",
        status: ctx.query.get("status") ?? "",
      }),
  ],
  [
    "GET",
    /^\/api\/orders\/([\w-]+)$/,
    (ctx) => store.getOrder(ctx.db, customer(ctx), ctx.params[0]),
  ],
  [
    "POST",
    /^\/api\/orders\/([\w-]+)\/cancel$/,
    (ctx) => store.cancelOrder(ctx.db, customer(ctx), ctx.params[0]),
  ],
  [
    "POST",
    /^\/api\/orders\/([\w-]+)\/returns$/,
    (ctx) =>
      store.requestReturn(
        ctx.db,
        customer(ctx),
        ctx.params[0],
        ctx.body.quantities ?? {},
        String(ctx.body.reason ?? ""),
      ),
  ],
  [
    "POST",
    /^\/api\/admin\/orders\/([\w-]+)\/shipment$/,
    (ctx) =>
      store.advanceShipment(
        ctx.db,
        staff(ctx),
        ctx.params[0],
        ctx.body.status,
        String(ctx.body.note ?? ""),
      ),
  ],
  [
    "GET",
    /^\/api\/admin\/returns$/,
    (ctx) => {
      manager(ctx);
      return store.listReturns(ctx.db, ctx.query.get("status") ?? "requested");
    },
  ],
  [
    "POST",
    /^\/api\/admin\/returns\/(\d+)$/,
    (ctx) => {
      manager(ctx);
      return store.decideReturn(
        ctx.db,
        Number(ctx.params[0]),
        ctx.body.approve === true,
      );
    },
  ],
  [
    "POST",
    /^\/api\/admin\/products\/([\w-]+)\/restock$/,
    (ctx) => {
      manager(ctx);
      return {
        stock: store.restock(ctx.db, ctx.params[0], Number(ctx.body.quantity)),
      };
    },
  ],
];

export function createApp(
  db: Database,
  staticRoot: string | null = null,
): Server {
  return createServer((req, res) => {
    handle(db, staticRoot, req, res).catch((error) => {
      console.error(error);
      send(res, 500, { error: "Unexpected server error." });
    });
  });
}

async function handle(
  db: Database,
  staticRoot: string | null,
  req: IncomingMessage,
  res: ServerResponse,
) {
  const url = new URL(req.url ?? "/", "http://localhost");
  const cookies = Object.fromEntries(
    (req.headers.cookie ?? "")
      .split(";")
      .filter(Boolean)
      .map((pair) => pair.trim().split("=").map(decodeURIComponent)),
  );
  const outgoing: string[] = [];
  const setCookie = (name: string, value: string, maxAge = 14 * 86_400) =>
    outgoing.push(
      `${name}=${encodeURIComponent(value)}; Path=/; HttpOnly; SameSite=Lax; Max-Age=${maxAge}`,
    );
  if (!url.pathname.startsWith("/api/"))
    return serveStatic(staticRoot, url.pathname, res);
  try {
    // Requiring JSON on writes forces a CORS preflight, which with SameSite=Lax cookies blocks
    // cross-site form posts.
    if (
      req.method !== "GET" &&
      !String(req.headers["content-type"]).startsWith("application/json")
    ) {
      throw new store.HttpError(415, "Send JSON.");
    }
    const match = ROUTES.map(([method, pattern, handler]) => ({
      method,
      handler,
      found: url.pathname.match(pattern),
    })).filter((route) => route.found);
    if (!match.length) throw new store.HttpError(404, "No such API endpoint.");
    const route = match.find((candidate) => candidate.method === req.method);
    if (!route) throw new store.HttpError(405, "Method not allowed.");
    const body = req.method === "GET" ? {} : await readJson(req);
    const user = store.sessionUser(db, cookies.session);
    const result = route.handler({
      db,
      user,
      body,
      query: url.searchParams,
      params: route.found!.slice(1),
      cookies,
      setCookie,
    });
    res.setHeader("Set-Cookie", outgoing);
    send(res, 200, result ?? {});
  } catch (error) {
    if (!(error instanceof store.HttpError)) throw error;
    res.setHeader("Set-Cookie", outgoing);
    send(res, error.status, { error: error.message });
  }
}

async function readJson(req: IncomingMessage): Promise<any> {
  let size = 0;
  const chunks: Buffer[] = [];
  for await (const chunk of req) {
    size += chunk.length;
    if (size > MAX_BODY_BYTES)
      throw new store.HttpError(413, "Request too large.");
    chunks.push(chunk);
  }
  try {
    const body = chunks.length
      ? JSON.parse(Buffer.concat(chunks).toString("utf8"))
      : {};
    if (typeof body !== "object" || body === null || Array.isArray(body))
      throw new Error("not an object");
    return body;
  } catch {
    throw new store.HttpError(400, "Malformed JSON body.");
  }
}

async function serveStatic(
  root: string | null,
  pathname: string,
  res: ServerResponse,
) {
  if (!root)
    return send(res, 404, {
      error: "Run the Vite dev server for the UI, or build it first.",
    });
  const path = normalize(join(root, decodeURIComponent(pathname)));
  const file =
    path.startsWith(root) && extname(path) ? path : join(root, "index.html");
  try {
    const content = await readFile(file);
    res
      .writeHead(200, {
        "Content-Type": TYPES[extname(file)] ?? "application/octet-stream",
      })
      .end(content);
  } catch {
    send(res, 404, { error: "Not found." });
  }
}

function send(res: ServerResponse, status: number, payload: unknown) {
  if (res.headersSent) return void res.end();
  res
    .writeHead(status, {
      "Content-Type": "application/json",
      "Cache-Control": "no-store",
    })
    .end(JSON.stringify(payload));
}
