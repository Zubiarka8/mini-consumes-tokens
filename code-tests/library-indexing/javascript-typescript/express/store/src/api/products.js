import { Router } from "express";
import { imagesRouter } from "./images.js";
import { validateBody } from "./validate.js";

const NEW_PRODUCT = {
  slug: "string",
  name: "string",
  description: "string",
  category: "string",
  price_cents: "number",
};

export function productsApi(products) {
  const router = Router();

  // Load the product once for every route that names :slug.
  router.param("slug", (req, res, next, slug) => {
    req.product = products.get(slug, req.user);
    next();
  });

  router
    .route("/")
    .get((req, res) => {
      const { q = "", category = "", page = 1 } = req.query;
      const query = { q: String(q), category: String(category), page };
      res.json(products.list(query, req.user));
    })
    .post(validateBody(NEW_PRODUCT), (req, res) => {
      res.status(201).json(products.create(req.user, req.body));
    });

  router.get("/:slug", (req, res) => {
    res.json(req.product);
  });
  router.use("/:slug/images", imagesRouter(products));

  return router;
}
