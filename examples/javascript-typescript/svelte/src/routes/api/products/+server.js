import { json } from "@sveltejs/kit";
import { listProducts } from "../../../lib/server/products.js";

export function GET({ url, locals }) {
  return json(
    listProducts(locals.db, { q: url.searchParams.get("q") ?? "" }).items,
  );
}
