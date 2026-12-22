import { Router } from "express";
import {
  home,
  indexFavorites,
  indexProducts,
  showProduct,
  toggleFavorite,
} from "../controllers/products.js";
import { requireLogin } from "../middleware/access.js";
import { getProduct } from "../domain/services.js";

export const productsRouter = Router();

// Read-only stock level for public/js/stock-check.js. The handler lives in this file because the
// indexer joins a route to a handler declared in the same file.
export function stockLevel(req, res) {
  const { slug, stock } = getProduct(req.app.locals.db, req.params.slug);
  res.json({ slug, stock });
}

productsRouter.get("/", home);
productsRouter.get("/products", indexProducts);
productsRouter.get("/products/:slug", showProduct);
productsRouter.get("/stock/:slug", stockLevel);
productsRouter.get("/favorites", requireLogin, indexFavorites);
productsRouter.post("/favorites/:slug", requireLogin, toggleFavorite);
