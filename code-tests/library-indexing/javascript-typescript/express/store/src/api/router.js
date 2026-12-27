import express, { Router } from "express";
import { apiErrorHandler, apiNotFound } from "./errors.js";
import { productsApi } from "./products.js";

export function apiRouter({ products }) {
  const router = Router();
  // Parsed inside this router so a malformed body reaches its JSON error handler.
  router.use(express.json({ limit: "100kb" }));
  router.use("/products", productsApi(products));
  router.use(apiNotFound);
  router.use(apiErrorHandler);
  return router;
}
