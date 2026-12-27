import { Router } from "express";
import { showCheckout, submitOrder } from "../controllers/checkout.js";
import { join, showMembership } from "../controllers/membership.js";
import {
  cancel,
  indexOrders,
  moveShipment,
  returnItems,
  showOrder,
} from "../controllers/orders.js";
import { requireLogin } from "../middleware/access.js";

// Orders, checkout and membership need a signed-in user.
export const ordersRouter = Router();

ordersRouter.get("/checkout", requireLogin, showCheckout);
ordersRouter.post("/checkout", requireLogin, submitOrder);
ordersRouter.get("/membership", requireLogin, showMembership);
ordersRouter.post("/membership", requireLogin, join);
ordersRouter.get("/orders", requireLogin, indexOrders);
ordersRouter.get("/orders/:id", requireLogin, showOrder);
ordersRouter.post("/orders/:id/cancel", requireLogin, cancel);
ordersRouter.post("/orders/:id/returns", requireLogin, returnItems);
ordersRouter.post("/orders/:id/shipment", requireLogin, moveShipment);
