import { Router } from "express";
import {
  addItem,
  clearCart,
  removeItem,
  showCart,
  updateItem,
} from "../controllers/cart.js";

export const cartRouter = Router();

cartRouter.get("/", showCart);
cartRouter.post("/add", addItem);
cartRouter.post("/empty", clearCart);
cartRouter.post("/:slug", updateItem);
cartRouter.post("/:slug/remove", removeItem);
