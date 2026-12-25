import express from "express";
import { fileURLToPath } from "node:url";
import { loadSession } from "./middleware/session.js";
import { errorHandler, notFound } from "./middleware/errorHandler.js";
import { requestLogger } from "./middleware/requestLogger.js";
import { apiRouter } from "./api/router.js";
import { ProductRepository } from "./domain/productRepository.js";
import { createProductService } from "./domain/productService.js";
import { accountRouter } from "./routes/account.js";
import { adminRouter } from "./routes/admin.js";
import { cartRouter } from "./routes/cart.js";
import { ordersRouter } from "./routes/orders.js";
import { productsRouter } from "./routes/products.js";
import { formatMoney } from "./shared/money.js";

const here = (path) => fileURLToPath(new URL(path, import.meta.url));

export function health(req, res) {
  res.json({ status: "ok" });
}

export function createServices(db, repository = new ProductRepository(db)) {
  return { products: createProductService(repository) };
}

export function createApp(db, services = createServices(db)) {
  const app = express();
  app.locals.db = db;
  app.set("view engine", "ejs");
  app.set("views", here("../views"));
  app.disable("x-powered-by");
  app.use(requestLogger);
  app.locals.money = formatMoney;
  app.locals.day = (iso) => (iso ? String(iso).slice(0, 10) : "");

  // Bootstrap and the shared form rules are served locally: no CDN.
  app.use(
    "/vendor/bootstrap",
    express.static(here("../node_modules/bootstrap/dist")),
  );
  app.use(
    "/vendor/jquery",
    express.static(here("../node_modules/jquery/dist")),
  );
  app.use("/vendor/axios", express.static(here("../node_modules/axios/dist")));
  app.use("/shared", express.static(here("./shared")));
  app.use(express.static(here("../public")));
  app.use(express.urlencoded({ extended: false, limit: "64kb" }));
  app.get("/health", health);
  app.use(loadSession(db));
  app.use("/api", apiRouter(services));
  app.use("/", productsRouter);
  app.use("/", ordersRouter);
  app.use("/account", accountRouter);
  app.use("/cart", cartRouter);
  app.use("/admin", adminRouter);
  app.use(notFound);
  app.use(errorHandler);
  return app;
}
