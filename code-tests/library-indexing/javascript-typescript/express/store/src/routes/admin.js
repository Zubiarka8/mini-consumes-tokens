import { Router } from "express";
import { decide, restockProduct, showAdmin } from "../controllers/admin.js";
import { requireLogin, requireRole } from "../middleware/access.js";

export const adminRouter = Router();
adminRouter.use(requireLogin, requireRole("manager"));

adminRouter.get("/", showAdmin);
adminRouter.post("/restock", restockProduct);
adminRouter.post("/returns/:id", decide);
