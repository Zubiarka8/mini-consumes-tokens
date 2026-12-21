import { Router } from "express";
import {
  home,
  indexFavorites,
  indexProducts,
  showProduct,
  toggleFavorite,
} from "../controllers/products.js";
import { requireLogin } from "../middleware/access.js";

export const productsRouter = Router();

productsRouter.get("/", home);
productsRouter.get("/products", indexProducts);
productsRouter.get("/products/:slug", showProduct);
productsRouter.get("/favorites", requireLogin, indexFavorites);
productsRouter.post("/favorites/:slug", requireLogin, toggleFavorite);
