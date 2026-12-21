// Stable entry point for pages and the JSON route; the implementation lives in catalog.ts.
export {
  coverImage,
  findProduct,
  listProducts,
  searchProducts,
  type Product,
} from "./catalog.ts";
export { formatPrice } from "./money.ts";
