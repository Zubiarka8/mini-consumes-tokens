import { Router } from "express";
import {
  addAddress,
  login,
  logout,
  makeDefaultAddress,
  register,
  removeAddress,
  saveProfile,
  showAccount,
  showLogin,
  showRegister,
} from "../controllers/account.js";
import { requireLogin } from "../middleware/access.js";

export const accountRouter = Router();

accountRouter.get("/login", showLogin);
accountRouter.post("/login", login);
accountRouter.get("/register", showRegister);
accountRouter.post("/register", register);
accountRouter.post("/logout", logout);
accountRouter.get("/", requireLogin, showAccount);
accountRouter.post("/profile", requireLogin, saveProfile);
accountRouter.post("/addresses", requireLogin, addAddress);
accountRouter.post("/addresses/:id/default", requireLogin, makeDefaultAddress);
accountRouter.post("/addresses/:id/delete", requireLogin, removeAddress);
