import { Router } from "express";

export function imagesRouter(products) {
  // mergeParams exposes :slug from the parent router.
  const router = Router({ mergeParams: true });
  router.get("/", (req, res) => {
    res.json(products.gallery(req.params.slug));
  });
  return router;
}
