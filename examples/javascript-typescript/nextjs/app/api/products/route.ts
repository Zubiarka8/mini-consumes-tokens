import { listProducts } from "../../../lib/products.ts";

export function GET() {
  return Response.json(
    listProducts().map(({ slug, name, price_cents, stock, members_only }) => ({
      slug,
      name,
      price_cents,
      stock,
      members_only,
    })),
  );
}
